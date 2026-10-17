// Licences: what a payment buys. Stored in KV by email, extended (stacked)
// when the same email buys again, and handed to the Offload app as a signed
// token it can check offline with the public key built into the app.
//
// Token: base64url(JSON payload) + "." + base64url(Ed25519 signature)
// Payload: {v: 1, key, email, plan, expires_at (ISO), issued_at (ISO)}

import { addMonths, PLANS } from "./plans.js";
import { base64url, fromBase64, randomCode } from "./crypto.js";

const enc = new TextEncoder();

export function newLicenceKey() {
  return `OFFL-${randomCode(4)}-${randomCode(4)}-${randomCode(4)}-${randomCode(4)}`;
}

/**
 * Record a paid order as a licence. A licence still running is extended from
 * its end date; an expired or new one starts now.
 */
export async function grant(kv, { email, plan, provider, orderId, paymentId }, now = new Date()) {
  const key = `licence:${email}`;
  const current = JSON.parse((await kv.get(key)) || "null");
  // One order adds time once, however many times its payment is reported.
  if (current?.payments?.some((p) => p.provider === provider && p.orderId === orderId)) return current;
  const running = current && new Date(current.expires_at) > now;
  const from = running ? new Date(current.expires_at) : now;
  const licence = {
    key: current?.key || newLicenceKey(),
    email,
    plan,
    expires_at: addMonths(from, PLANS[plan].months).toISOString(),
    payments: [...(current?.payments || []), { provider, orderId, paymentId, plan, at: now.toISOString() }],
  };
  await kv.put(key, JSON.stringify(licence));
  await kv.put(`key:${licence.key}`, email);
  return licence;
}

export async function findByKey(kv, licenceKey) {
  const email = await kv.get(`key:${licenceKey}`);
  return email ? JSON.parse((await kv.get(`licence:${email}`)) || "null") : null;
}

async function signingKey(pkcs8Base64) {
  return crypto.subtle.importKey("pkcs8", fromBase64(pkcs8Base64), { name: "Ed25519" }, false, ["sign"]);
}

export async function signLicence(licence, pkcs8Base64, now = new Date()) {
  const payload = { v: 1, key: licence.key, email: licence.email, plan: licence.plan, expires_at: licence.expires_at, issued_at: now.toISOString() };
  const body = base64url(enc.encode(JSON.stringify(payload)));
  const sig = new Uint8Array(await crypto.subtle.sign("Ed25519", await signingKey(pkcs8Base64), enc.encode(body)));
  return `${body}.${base64url(sig)}`;
}

/** What the app does offline: check the signature and the expiry. */
export async function verifyLicenceToken(token, publicKeyRawBase64, now = new Date()) {
  const [body, sig] = String(token).split(".");
  if (!body || !sig) return null;
  const key = await crypto.subtle.importKey("raw", fromBase64(publicKeyRawBase64), { name: "Ed25519" }, false, ["verify"]);
  if (!(await crypto.subtle.verify("Ed25519", key, fromBase64(sig), enc.encode(body)))) return null;
  const payload = JSON.parse(new TextDecoder().decode(fromBase64(body)));
  return new Date(payload.expires_at) > now ? payload : null;
}
