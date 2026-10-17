// node --test website/api/checkout/checkout.test.mjs
// The checkout Worker against fake Stripe, Razorpay, Resend, KV and rate
// limiter; real WebCrypto for every signature (webhooks and licences).
import { test } from "node:test";
import assert from "node:assert/strict";
import worker, { fulfil } from "./checkout.js";
import { stripe, razorpay, STRIPE_TOLERANCE_SECONDS } from "./gateways.js";
import { addMonths, priceOf } from "./plans.js";
import { verifyLicenceToken } from "./licence.js";
import { base64url, hmacSha256Hex } from "./crypto.js";

const SITE = "https://offload-osmo.vercel.app";

async function keyPair() {
  const { privateKey, publicKey } = await crypto.subtle.generateKey({ name: "Ed25519" }, true, ["sign", "verify"]);
  const pkcs8 = new Uint8Array(await crypto.subtle.exportKey("pkcs8", privateKey));
  const raw = new Uint8Array(await crypto.subtle.exportKey("raw", publicKey));
  return { priv: Buffer.from(pkcs8).toString("base64"), pub: Buffer.from(raw).toString("base64") };
}

async function setup(extra = {}) {
  const kv = new Map();
  const calls = [];
  globalThis.fetch = async (url, init) => {
    calls.push({ url: String(url), init });
    if (String(url).includes("api.stripe.com")) return Response.json({ id: "cs_test_1", url: "https://checkout.stripe.com/c/pay/cs_test_1" });
    if (String(url).includes("api.razorpay.com")) return Response.json({ id: "order_rzp_1" });
    return Response.json({});
  };
  const keys = await keyPair();
  const env = {
    STRIPE_SECRET_KEY: "sk_test_x", STRIPE_WEBHOOK_SECRET: "whsec_x",
    RAZORPAY_KEY_ID: "rzp_test_x", RAZORPAY_KEY_SECRET: "rzp_secret", RAZORPAY_WEBHOOK_SECRET: "rzp_whsec",
    LICENSE_SIGNING_KEY: keys.priv, PRICE_INR_3M: "74900", SITE_URL: SITE, ALLOWED_ORIGINS: SITE,
    CHECKOUT: { get: async (k) => kv.get(k) ?? null, put: async (k, v) => void kv.set(k, v) },
    IP_LIMITER: { limit: async () => ({ success: true }) },
    ...extra,
  };
  return { env, kv, calls, pub: keys.pub };
}

function post(path, body, { origin = SITE, headers = {}, raw } = {}) {
  const h = { "Content-Type": "application/json", "CF-Connecting-IP": "203.0.113.7", ...headers };
  if (origin) h.Origin = origin;
  return new Request(`https://worker.example${path}`, { method: "POST", headers: h, body: raw ?? JSON.stringify(body) });
}

async function stripeWebhook(env, event, { t = Math.floor(Date.now() / 1000), secret = env.STRIPE_WEBHOOK_SECRET } = {}) {
  const raw = JSON.stringify(event);
  const sig = await hmacSha256Hex(secret, `${t}.${raw}`);
  return post("/webhook/stripe", null, { origin: null, raw, headers: { "Stripe-Signature": `t=${t},v1=${sig}` } });
}

const paidSession = (id = "cs_test_1", amount = 900, currency = "usd", eventId = "evt_1") => ({
  id: eventId, type: "checkout.session.completed",
  data: { object: { id, payment_status: "paid", payment_intent: "pi_1", amount_total: amount, currency } },
});

test("prices: USD from the site, INR only once it is set", () => {
  assert.equal(priceOf("3m", "usd"), 900);
  assert.equal(priceOf("1y", "usd"), 2900);
  assert.equal(priceOf("1y", "inr", { PRICE_INR_1Y: "" }), null);
  assert.equal(priceOf("3m", "inr", { PRICE_INR_3M: "74900" }), 74900);
  assert.equal(priceOf("free", "usd"), null);
  assert.equal(addMonths(new Date("2026-11-30T10:00:00Z"), 3).toISOString(), "2027-02-28T10:00:00.000Z");
});

test("fails closed until set up, and only answers the site", async () => {
  const { env } = await setup({ LICENSE_SIGNING_KEY: undefined });
  assert.equal((await worker.fetch(post("/checkout", { plan: "3m", provider: "stripe", email: "a@b.co" }), env)).status, 503);
  const ready = await setup();
  assert.equal((await worker.fetch(post("/checkout", { plan: "3m" }, { origin: "https://evil.example" }), ready.env)).status, 403);
  const noStripe = await setup({ STRIPE_SECRET_KEY: "" });
  const res = await worker.fetch(post("/checkout", { plan: "3m", provider: "stripe", email: "a@b.co" }), noStripe.env);
  assert.equal(res.status, 503);
});

test("Stripe: checkout session at the server's price, then a signed webhook grants a licence", async () => {
  const { env, kv, calls, pub } = await setup();
  const res = await worker.fetch(post("/checkout", { plan: "3m", provider: "stripe", currency: "usd", email: "Mic@Example.com" }), env);
  assert.equal(res.status, 200);
  assert.deepEqual(await res.json(), { provider: "stripe", orderId: "cs_test_1", url: "https://checkout.stripe.com/c/pay/cs_test_1" });
  const sent = new URLSearchParams(calls[0].init.body);
  assert.equal(sent.get("line_items[0][price_data][unit_amount]"), "900");
  assert.equal(sent.get("customer_email"), "mic@example.com");
  assert.match(calls[0].init.headers["Idempotency-Key"], /^offload-ord_/);

  const hook = await worker.fetch(await stripeWebhook(env, paidSession()), env);
  assert.deepEqual(await hook.json(), { result: "granted" });
  const licence = JSON.parse(kv.get("licence:mic@example.com"));
  assert.match(licence.key, /^OFFL-[A-Z2-9]{4}-[A-Z2-9]{4}-[A-Z2-9]{4}-[A-Z2-9]{4}$/);

  // The app swaps the key for a signed token it can check offline.
  const tok = await worker.fetch(post("/licence", { key: licence.key.toLowerCase() }, { origin: null }), env);
  const { token } = await tok.json();
  const payload = await verifyLicenceToken(token, pub);
  assert.equal(payload.email, "mic@example.com");
  assert.equal(payload.plan, "3m");
  assert.equal(await verifyLicenceToken(token.slice(0, -2) + "xx", pub), null, "a tampered token is refused");
});

test("Stripe webhooks: bad signature, stale timestamp, wrong amount and re-sends change nothing", async () => {
  const { env, kv } = await setup();
  await worker.fetch(post("/checkout", { plan: "3m", provider: "stripe", email: "a@b.co" }), env);
  assert.equal((await worker.fetch(await stripeWebhook(env, paidSession(), { secret: "whsec_wrong" }), env)).status, 400);
  const stale = Math.floor(Date.now() / 1000) - STRIPE_TOLERANCE_SECONDS - 5;
  assert.equal((await worker.fetch(await stripeWebhook(env, paidSession(), { t: stale }), env)).status, 400);
  assert.deepEqual(await (await worker.fetch(await stripeWebhook(env, paidSession("cs_test_1", 100)), env)).json(), { result: "amount_mismatch" });
  assert.equal(kv.get("licence:a@b.co"), undefined);

  await worker.fetch(await stripeWebhook(env, paidSession()), env);
  const first = JSON.parse(kv.get("licence:a@b.co")).expires_at;
  assert.deepEqual(await (await worker.fetch(await stripeWebhook(env, paidSession()), env)).json(), { result: "duplicate" });
  // Same order reported under a new event id: still only one grant.
  await worker.fetch(await stripeWebhook(env, paidSession("cs_test_1", 900, "usd", "evt_2")), env);
  assert.equal(JSON.parse(kv.get("licence:a@b.co")).expires_at, first);
});

test("Razorpay: order, signed checkout confirmation, and a webhook for the same payment add time once", async () => {
  const { env, kv, calls } = await setup();
  const res = await worker.fetch(post("/checkout", { plan: "3m", provider: "razorpay", currency: "inr", email: "r@b.co" }), env);
  assert.deepEqual(await res.json(), { provider: "razorpay", orderId: "order_rzp_1", keyId: "rzp_test_x", amount: 74900, currency: "inr" });
  assert.equal(JSON.parse(calls[0].init.body).currency, "INR");

  const signature = await hmacSha256Hex("rzp_secret", "order_rzp_1|pay_1");
  assert.equal((await worker.fetch(post("/razorpay/verify", { order_id: "order_rzp_1", payment_id: "pay_1", signature: "00" + signature.slice(2) }), env)).status, 400);
  const ok = await worker.fetch(post("/razorpay/verify", { order_id: "order_rzp_1", payment_id: "pay_1", signature }), env);
  const { licence_key, expires_at } = await ok.json();
  assert.match(licence_key, /^OFFL-/);

  const raw = JSON.stringify({ event: "payment.captured", payload: { payment: { entity: { id: "pay_1", order_id: "order_rzp_1", amount: 74900, currency: "INR" } } } });
  const hook = post("/webhook/razorpay", null, { origin: null, raw, headers: { "X-Razorpay-Signature": await hmacSha256Hex("rzp_whsec", raw), "X-Razorpay-Event-Id": "evt_r1" } });
  assert.deepEqual(await (await worker.fetch(hook, env)).json(), { result: "granted" });
  assert.equal(JSON.parse(kv.get("licence:r@b.co")).expires_at, expires_at, "the webhook didn't add a second 3 months");
});

test("buying again extends a running licence from its end date", async () => {
  const { env, kv } = await setup();
  const now = new Date("2026-10-17T12:00:00Z");
  for (const [orderId, plan, eventId] of [["o1", "3m", "e1"], ["o2", "1y", "e2"]]) {
    await env.CHECKOUT.put(`order:stripe:${orderId}`, JSON.stringify({ orderId, plan, email: "s@b.co", amount: 1, currency: "usd" }));
    await fulfil("stripe", { eventId, orderId, paymentId: `pi_${orderId}`, amount: 1, currency: "usd" }, env, now);
  }
  const licence = JSON.parse(kv.get("licence:s@b.co"));
  assert.equal(licence.expires_at, "2028-01-17T12:00:00.000Z"); // 3 + 12 months
  assert.equal(licence.payments.length, 2);
});

test("ended and unknown licence keys get no token", async () => {
  const { env } = await setup();
  await env.CHECKOUT.put("key:OFFL-OLD", "old@b.co");
  await env.CHECKOUT.put("licence:old@b.co", JSON.stringify({ key: "OFFL-OLD", email: "old@b.co", plan: "3m", expires_at: "2020-01-01T00:00:00Z" }));
  assert.equal((await worker.fetch(post("/licence", { key: "OFFL-OLD" }, { origin: null }), env)).status, 410);
  assert.equal((await worker.fetch(post("/licence", { key: "OFFL-NOPE" }, { origin: null }), env)).status, 404);
});

test("base64url has no padding or unsafe characters", () => {
  assert.equal(base64url(new Uint8Array([251, 255, 254])), "-__-");
  assert.equal(stripe.paidEvent(JSON.stringify({ type: "invoice.paid" })), null);
  assert.equal(razorpay.paidEvent(JSON.stringify({ event: "payment.failed" })), null);
});
