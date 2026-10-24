// Payment provider behind one interface. The adapter:
//
//   configured(env)                      -> boolean: its keys are all set
//   createOrder({amount, currency, plan, email, orderRef, successUrl, cancelUrl}, env)
//                                        -> {orderId, ...what the website needs to pay}
//   verifyWebhook(rawBody, headers, env) -> boolean: signed by the provider
//   paidEvent(rawBody)                   -> {eventId, orderId, paymentId, amount, currency} | null
//
// Secrets stay in the Worker (wrangler secrets). The website gets a hosted
// checkout URL (Stripe) and redirects to it.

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

export const GATEWAYS = { stripe };
