// node website/api/checkout/scripts/license-fixture.mjs > desktop/src-tauri/fixtures/license/tokens.json
// Tokens signed by this Worker's own code with a throwaway TEST key, so the
// Offload app's Rust check is tested against exactly what the Worker issues.
// The test key is public on purpose; it is not the real signing key.
import { signLicence } from "../licence.js";

const { privateKey, publicKey } = await crypto.subtle.generateKey({ name: "Ed25519" }, true, ["sign", "verify"]);
const priv = Buffer.from(await crypto.subtle.exportKey("pkcs8", privateKey)).toString("base64");
const pub = Buffer.from(await crypto.subtle.exportKey("raw", publicKey)).toString("base64");
const at = new Date("2026-10-17T12:00:00.000Z");
const base = { key: "OFFL-TEST-TEST-TEST-TEST", email: "test@example.com" };
const valid = await signLicence({ ...base, plan: "1y", expires_at: "2099-01-01T00:00:00.000Z" }, priv, at);
const expired = await signLicence({ ...base, plan: "3m", expires_at: "2026-01-17T12:00:00.000Z" }, priv, at);
const [body, sig] = valid.split(".");
const tampered = `${body.slice(0, -4)}AAAA.${sig}`;
console.log(JSON.stringify({ test_public_key: pub, valid, expired, tampered }, null, 2));
