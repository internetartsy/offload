// node website/api/checkout/scripts/licence-keys.mjs
// Makes the Ed25519 key pair for signing licences. The private key goes to the
// Worker (wrangler secret put LICENSE_SIGNING_KEY) and nowhere else; the public
// key is built into the Offload app so it can check licences offline.
const { privateKey, publicKey } = await crypto.subtle.generateKey({ name: "Ed25519" }, true, ["sign", "verify"]);
const b64 = (buf) => Buffer.from(buf).toString("base64");
console.log("LICENSE_SIGNING_KEY (private, PKCS#8, keep secret):");
console.log(b64(await crypto.subtle.exportKey("pkcs8", privateKey)));
console.log("\nPublic key for the Offload app (raw, base64):");
console.log(b64(await crypto.subtle.exportKey("raw", publicKey)));
