// Paid-plan checkout for Offload: a Cloudflare Worker. The website's pricing
// buttons start a payment here; the payment provider's webhook (or, for
// Razorpay, the page's signed confirmation) turns it into a licence; the
// Offload app swaps a licence key for a signed licence token.
//
// Routes
//   POST /checkout          {plan: "3m"|"1y", provider: "stripe"|"razorpay", currency: "usd"|"inr", email}
//                           -> Stripe: {provider, url}   Razorpay: {provider, orderId, keyId, amount, currency}
//   POST /razorpay/verify   {order_id, payment_id, signature} from Razorpay Checkout -> {licence_key}
//   POST /webhook/stripe    Stripe event (signed)        -> 200
//   POST /webhook/razorpay  Razorpay event (signed)      -> 200
//   POST /licence           {key} from the Offload app   -> {token, expires_at}
//
// Fails closed: without the provider's keys, the signing key or the storage
// it answers 503 and charges nothing.
//
// Settings (wrangler.toml; secrets via `wrangler secret put`):
//   STRIPE_SECRET_KEY, STRIPE_WEBHOOK_SECRET                     secrets (Stripe)
//   RAZORPAY_KEY_ID, RAZORPAY_KEY_SECRET, RAZORPAY_WEBHOOK_SECRET  secrets (Razorpay)
//   LICENSE_SIGNING_KEY   secret; Ed25519 private key, PKCS#8, base64
//   PRICE_INR_3M, PRICE_INR_1Y   paise; INR is offered only when set
//   SITE_URL              where buyers come back to, e.g. https://offload-osmo.vercel.app
//   ALLOWED_ORIGINS       comma-separated site origins
//   RESEND_API_KEY, FROM_EMAIL   optional: email the licence key to the buyer
//   CHECKOUT              KV namespace (orders, licences, processed events)
//   IP_LIMITER            rate-limit binding

import { GATEWAYS, razorpay } from "./gateways.js";
import { findByKey, grant, signLicence } from "./licence.js";
import { PLANS, priceOf } from "./plans.js";
import { randomCode } from "./crypto.js";

const EMAIL = /^[^\s@]+@[^\s@]+\.[^\s@]{2,}$/;
const MAX_BODY_BYTES = 64 * 1024;
const EVENT_TTL_SECONDS = 90 * 24 * 60 * 60;
const ORDER_TTL_SECONDS = 30 * 24 * 60 * 60;

function allowedOrigins(env) {
  return String(env.ALLOWED_ORIGINS || "").split(",").map((o) => o.trim().replace(/\/$/, "")).filter(Boolean);
}

function cors(origin) {
  const headers = { Vary: "Origin" };
  if (origin) {
    headers["Access-Control-Allow-Origin"] = origin;
    headers["Access-Control-Allow-Methods"] = "POST, OPTIONS";
    headers["Access-Control-Allow-Headers"] = "Content-Type";
    headers["Access-Control-Max-Age"] = "600";
  }
  return headers;
}

function json(body, status, origin = null) {
  return new Response(JSON.stringify(body), { status, headers: { "Content-Type": "application/json", ...cors(origin) } });
}

async function readJson(request) {
  const raw = await request.text();
  if (raw.length > MAX_BODY_BYTES) return { error: json({ error: "Too large." }, 413) };
  try {
    return { raw, body: JSON.parse(raw) };
  } catch {
    return { error: json({ error: "Send JSON." }, 400) };
  }
}

async function underLimit(request, env) {
  const ip = request.headers.get("CF-Connecting-IP") || "unknown";
  return (await env.IP_LIMITER.limit({ key: ip })).success;
}

const storageReady = (env) => Boolean(env.CHECKOUT && env.IP_LIMITER && env.LICENSE_SIGNING_KEY);

// ---- the common logic, whichever provider ----------------------------------

/** Start a payment: price it, remember the order, ask the provider. */
export async function startCheckout({ plan, provider, currency, email }, env) {
  const gateway = GATEWAYS[provider];
  if (!gateway || !PLANS[plan]) return { status: 400, body: { error: "Pick a plan and a way to pay." } };
  if (!gateway.configured(env)) return { status: 503, body: { error: "That way to pay isn't set up yet." } };
  const amount = priceOf(plan, currency, env);
  if (!amount) return { status: 400, body: { error: "That plan isn't on sale in that currency." } };
  if (!EMAIL.test(email)) return { status: 400, body: { error: "That email address doesn't look right." } };

  const orderRef = `ord_${randomCode(16)}`;
  const site = String(env.SITE_URL || "").replace(/\/$/, "");
  const order = await gateway.createOrder(
    { amount, currency, plan, email, orderRef, successUrl: `${site}/#thanks`, cancelUrl: `${site}/#pricing` },
    env,
  );
  // The amount is fixed here, server side; a payment for anything else is refused.
  const record = { provider, orderId: order.orderId, orderRef, plan, email, amount, currency, created_at: new Date().toISOString() };
  await env.CHECKOUT.put(`order:${provider}:${order.orderId}`, JSON.stringify(record), { expirationTtl: ORDER_TTL_SECONDS });
  return { status: 200, body: { provider, ...order } };
}

/**
 * A provider says an order is paid. Check it against the stored order, grant
 * or extend the licence once, and remember the event so a re-sent webhook does
 * nothing.
 */
export async function fulfil(provider, paid, env, now = new Date()) {
  const eventKey = `event:${provider}:${paid.eventId}`;
  if (await env.CHECKOUT.get(eventKey)) return { status: "duplicate" };
  const order = JSON.parse((await env.CHECKOUT.get(`order:${provider}:${paid.orderId}`)) || "null");
  if (!order) return { status: "unknown_order" };
  if (order.amount !== paid.amount || order.currency !== paid.currency) return { status: "amount_mismatch" };

  const licence = await grant(env.CHECKOUT, { email: order.email, plan: order.plan, provider, orderId: order.orderId, paymentId: paid.paymentId }, now);
  await env.CHECKOUT.put(eventKey, "1", { expirationTtl: EVENT_TTL_SECONDS });
  await env.CHECKOUT.put(`order:${provider}:${order.orderId}`, JSON.stringify({ ...order, fulfilled: licence.key }), { expirationTtl: ORDER_TTL_SECONDS });
  await emailLicence(licence, env).catch(() => {}); // the licence stands even if the email fails
  return { status: "granted", licence };
}

async function emailLicence(licence, env) {
  if (!env.RESEND_API_KEY || !env.FROM_EMAIL) return;
  const until = new Date(licence.expires_at).toUTCString().slice(5, 16);
  const text = `Thanks for getting Offload.\n\nYour licence key: ${licence.key}\nCloud backup is on until ${until}.\n\nKeep this email: you paste the key into Offload to turn cloud backup on.`;
  await fetch("https://api.resend.com/emails", {
    method: "POST",
    headers: { Authorization: `Bearer ${env.RESEND_API_KEY}`, "Content-Type": "application/json" },
    body: JSON.stringify({ from: env.FROM_EMAIL, to: [licence.email], subject: "Your Offload licence key", text }),
  });
}

// ---- routes -----------------------------------------------------------------

export default {
  async fetch(request, env) {
    const url = new URL(request.url);
    const requestOrigin = (request.headers.get("Origin") || "").replace(/\/$/, "");
    const origin = allowedOrigins(env).includes(requestOrigin) ? requestOrigin : null;
    const fromSite = url.pathname === "/checkout" || url.pathname === "/razorpay/verify";

    if (request.method === "OPTIONS") return new Response(null, { status: fromSite && origin ? 204 : 403, headers: cors(fromSite ? origin : null) });
    if (request.method !== "POST") return json({ error: "POST only" }, 405);
    if (fromSite && !origin) return json({ error: "Not allowed from this site." }, 403);
    if (!storageReady(env)) return json({ error: "Checkout isn't set up yet." }, 503, origin);

    // Webhooks: signature on the raw body is the only trust.
    const hook = url.pathname.match(/^\/webhook\/(stripe|razorpay)$/);
    if (hook) {
      const gateway = GATEWAYS[hook[1]];
      if (!gateway.configured(env)) return json({ error: "not configured" }, 503);
      const raw = await request.text();
      if (raw.length > MAX_BODY_BYTES || !(await gateway.verifyWebhook(raw, request.headers, env))) return json({ error: "bad signature" }, 400);
      const paid = gateway.paidEvent(raw, request.headers);
      if (!paid) return json({ ignored: true }, 200); // other event types
      const result = await fulfil(gateway.id, paid, env);
      return json({ result: result.status }, 200); // 200 either way, so the provider stops retrying
    }

    if (!(await underLimit(request, env))) return json({ error: "Too many requests. Try again in a minute." }, 429, origin);
    const { body, error } = await readJson(request);
    if (error) return error;

    if (url.pathname === "/checkout") {
      try {
        const email = String(body.email || "").trim().toLowerCase().slice(0, 254);
        const currency = String(body.currency || "usd").toLowerCase();
        const out = await startCheckout({ plan: body.plan, provider: body.provider, currency, email }, env);
        return json(out.body, out.status, origin);
      } catch {
        return json({ error: "The payment page didn't open. Try again in a minute." }, 502, origin);
      }
    }

    if (url.pathname === "/razorpay/verify") {
      if (!razorpay.configured(env)) return json({ error: "That way to pay isn't set up yet." }, 503, origin);
      if (!(await razorpay.verifyCheckout(body, env))) return json({ error: "That payment couldn't be confirmed." }, 400, origin);
      const order = JSON.parse((await env.CHECKOUT.get(`order:razorpay:${body.order_id}`)) || "null");
      if (!order) return json({ error: "That payment couldn't be confirmed." }, 400, origin);
      const result = await fulfil("razorpay", { eventId: `checkout:${body.payment_id}`, orderId: body.order_id, paymentId: body.payment_id, amount: order.amount, currency: order.currency }, env);
      const licence = result.licence || (await findByKey(env.CHECKOUT, order.fulfilled || ""));
      return licence ? json({ licence_key: licence.key, expires_at: licence.expires_at }, 200, origin) : json({ error: "That payment couldn't be confirmed." }, 400, origin);
    }

    if (url.pathname === "/licence") {
      const licence = await findByKey(env.CHECKOUT, String(body.key || "").trim().toUpperCase());
      if (!licence) return json({ error: "That licence key isn't known." }, 404);
      if (new Date(licence.expires_at) <= new Date()) return json({ error: "That licence has ended.", expires_at: licence.expires_at }, 410);
      return json({ token: await signLicence(licence, env.LICENSE_SIGNING_KEY), expires_at: licence.expires_at }, 200);
    }

    return json({ error: "Not found" }, 404, origin);
  },
};
