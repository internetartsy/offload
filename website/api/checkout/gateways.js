// Payment providers behind one interface, so the checkout logic never knows
// which one it is talking to. Each adapter:
//
//   configured(env)                      -> boolean: its keys are all set
//   createOrder({amount, currency, plan, email, orderRef, successUrl, cancelUrl}, env)
//                                        -> {orderId, ...what the website needs to pay}
//   verifyWebhook(rawBody, headers, env) -> boolean: signed by the provider
//   paidEvent(rawBody)                   -> {eventId, orderId, paymentId, amount, currency} | null
//
// Secrets stay in the Worker (wrangler secrets). The website only ever gets a
// hosted checkout URL (Stripe) or a public key id + order id (Razorpay).

import { hmacSha256Hex, safeEqual } from "./crypto.js";
import { PLANS } from "./plans.js";

/** How old a Stripe webhook may be before it is refused (replay window). */
export const STRIPE_TOLERANCE_SECONDS = 300;

function form(params, prefix = "", out = new URLSearchParams()) {
  for (const [k, v] of Object.entries(params)) {
    const key = prefix ? `${prefix}[${k}]` : k;
    if (v !== null && typeof v === "object") form(v, key, out);
    else if (v !== undefined) out.append(key, String(v));
  }
  return out;
}

export const stripe = {
  id: "stripe",
  configured: (env) => Boolean(env.STRIPE_SECRET_KEY && env.STRIPE_WEBHOOK_SECRET),

  /** A hosted Stripe Checkout page; the website redirects to `url`. */
  async createOrder({ amount, currency, plan, email, orderRef, successUrl, cancelUrl }, env) {
    const body = form({
      mode: "payment",
      customer_email: email,
      client_reference_id: orderRef,
      success_url: successUrl,
      cancel_url: cancelUrl,
      line_items: { 0: { quantity: 1, price_data: { currency, unit_amount: amount, product_data: { name: PLANS[plan].name } } } },
      metadata: { order_ref: orderRef, plan },
    });
    const res = await fetch("https://api.stripe.com/v1/checkout/sessions", {
      method: "POST",
      headers: {
        Authorization: `Bearer ${env.STRIPE_SECRET_KEY}`,
        "Content-Type": "application/x-www-form-urlencoded",
        // A retried request never makes a second session.
        "Idempotency-Key": `offload-${orderRef}`,
      },
      body,
    });
    const out = await res.json().catch(() => ({}));
    if (!res.ok || !out.id || !out.url) throw new Error(`stripe: ${out.error?.message || res.status}`);
    return { orderId: out.id, url: out.url };
  },

  /** Stripe-Signature: t=<unix>,v1=<hex HMAC-SHA256 of "t.rawBody">. */
  async verifyWebhook(rawBody, headers, env, now = Date.now()) {
    const header = headers.get("Stripe-Signature") || "";
    const parts = Object.fromEntries(header.split(",").map((p) => p.split("=", 2)).filter((p) => p.length === 2));
    const t = Number(parts.t);
    if (!t || Math.abs(now / 1000 - t) > STRIPE_TOLERANCE_SECONDS) return false;
    const signatures = header.split(",").filter((p) => p.startsWith("v1=")).map((p) => p.slice(3));
    const expected = await hmacSha256Hex(env.STRIPE_WEBHOOK_SECRET, `${t}.${rawBody}`);
    return signatures.some((s) => safeEqual(s, expected));
  },

  paidEvent(rawBody) {
    const e = JSON.parse(rawBody);
    const s = e?.data?.object;
    if (e?.type !== "checkout.session.completed" || s?.payment_status !== "paid") return null;
    return { eventId: e.id, orderId: s.id, paymentId: s.payment_intent || s.id, amount: s.amount_total, currency: s.currency };
  },
};

export const razorpay = {
  id: "razorpay",
  configured: (env) => Boolean(env.RAZORPAY_KEY_ID && env.RAZORPAY_KEY_SECRET && env.RAZORPAY_WEBHOOK_SECRET),

  /** A Razorpay order; the website opens Razorpay Checkout with keyId + orderId. */
  async createOrder({ amount, currency, plan, email, orderRef }, env) {
    const res = await fetch("https://api.razorpay.com/v1/orders", {
      method: "POST",
      headers: {
        Authorization: `Basic ${btoa(`${env.RAZORPAY_KEY_ID}:${env.RAZORPAY_KEY_SECRET}`)}`,
        "Content-Type": "application/json",
      },
      body: JSON.stringify({ amount, currency: currency.toUpperCase(), receipt: orderRef, notes: { order_ref: orderRef, plan, email } }),
    });
    const out = await res.json().catch(() => ({}));
    if (!res.ok || !out.id) throw new Error(`razorpay: ${out.error?.description || res.status}`);
    return { orderId: out.id, keyId: env.RAZORPAY_KEY_ID, amount, currency };
  },

  /** The handler signature Razorpay Checkout returns to the page. */
  async verifyCheckout({ order_id, payment_id, signature }, env) {
    if (!order_id || !payment_id || !signature) return false;
    return safeEqual(signature, await hmacSha256Hex(env.RAZORPAY_KEY_SECRET, `${order_id}|${payment_id}`));
  },

  /** X-Razorpay-Signature: hex HMAC-SHA256 of the raw body with the webhook secret. */
  async verifyWebhook(rawBody, headers, env) {
    const sig = headers.get("X-Razorpay-Signature") || "";
    return safeEqual(sig, await hmacSha256Hex(env.RAZORPAY_WEBHOOK_SECRET, rawBody));
  },

  paidEvent(rawBody, headers) {
    const e = JSON.parse(rawBody);
    const p = e?.payload?.payment?.entity;
    if (!["payment.captured", "order.paid"].includes(e?.event) || !p?.order_id) return null;
    // Razorpay's event id is a header; fall back to the payment id.
    const eventId = headers?.get?.("X-Razorpay-Event-Id") || `${e.event}:${p.id}`;
    return { eventId, orderId: p.order_id, paymentId: p.id, amount: p.amount, currency: String(p.currency || "").toLowerCase() };
  },
};

export const GATEWAYS = { stripe, razorpay };
