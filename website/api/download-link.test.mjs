// node --test website/api/download-link.test.mjs
// The email Worker against fake Resend, Turnstile, rate limiter and KV.
import { test } from "node:test";
import assert from "node:assert/strict";
import worker, { PER_RECIPIENT_PER_DAY } from "./download-link.js";

const SITE = "https://offload-osmo.vercel.app";

function setup({ limit = 99, turnstile = { success: true, hostname: "offload-osmo.vercel.app" } } = {}) {
  const sent = [];
  const kv = new Map();
  let calls = 0;
  globalThis.fetch = async (url, init) => {
    if (String(url).includes("turnstile")) return new Response(JSON.stringify(turnstile));
    sent.push(JSON.parse(init.body));
    return new Response("{}", { status: 200 });
  };
  const env = {
    RESEND_API_KEY: "re_test", TURNSTILE_SECRET: "ts_test", FROM_EMAIL: "Offload <d@example.com>",
    DOWNLOAD_BASE: "https://example.com/dl", ALLOWED_ORIGINS: `${SITE}, https://offload.app`,
    IP_LIMITER: { limit: async () => ({ success: ++calls <= limit }) },
    SENT: { get: async (k) => kv.get(k) ?? null, put: async (k, v) => void kv.set(k, v) },
  };
  return { env, sent, kv };
}

function post(body, { origin = SITE, ip = "203.0.113.7", type = "application/json" } = {}) {
  const headers = { "Content-Type": type, "CF-Connecting-IP": ip };
  if (origin) headers.Origin = origin;
  return new Request("https://worker.example/", { method: "POST", headers, body: JSON.stringify(body) });
}

const ok = { email: "Person@Example.com", system: "mac", turnstile: "token" };

test("sends from a listed origin with a valid Turnstile token", async () => {
  const { env, sent } = setup();
  const res = await worker.fetch(post(ok), env);
  assert.equal(res.status, 200);
  assert.equal(res.headers.get("Access-Control-Allow-Origin"), SITE);
  assert.deepEqual(sent[0].to, ["person@example.com"]);
});

test("refuses unknown and missing origins, and never answers CORS with *", async () => {
  const { env, sent } = setup();
  for (const origin of ["https://evil.example", null]) {
    const res = await worker.fetch(post(ok, { origin }), env);
    assert.equal(res.status, 403);
    assert.equal(res.headers.get("Access-Control-Allow-Origin"), null);
  }
  const pre = await worker.fetch(new Request("https://worker.example/", { method: "OPTIONS", headers: { Origin: "https://evil.example" } }), env);
  assert.equal(pre.status, 403);
  assert.equal(sent.length, 0);
});

test("fails closed when anything is unconfigured", async () => {
  for (const missing of ["TURNSTILE_SECRET", "ALLOWED_ORIGINS", "IP_LIMITER", "SENT", "RESEND_API_KEY"]) {
    const { env, sent } = setup();
    delete env[missing];
    const res = await worker.fetch(post(ok), env);
    assert.ok([403, 503].includes(res.status), `${missing} -> ${res.status}`);
    assert.equal(sent.length, 0, missing);
  }
});

test("requires a valid Turnstile token issued on this site", async () => {
  for (const turnstile of [{ success: false }, { success: true, hostname: "evil.example" }]) {
    const { env, sent } = setup({ turnstile });
    assert.equal((await worker.fetch(post(ok), env)).status, 403);
    assert.equal(sent.length, 0);
  }
  const { env, sent } = setup();
  assert.equal((await worker.fetch(post({ ...ok, turnstile: "" }), env)).status, 403);
  assert.equal(sent.length, 0);
});

test("throttles per IP", async () => {
  const { env, sent } = setup({ limit: 1 });
  assert.equal((await worker.fetch(post(ok), env)).status, 200);
  assert.equal((await worker.fetch(post({ ...ok, email: "other@example.com" }), env)).status, 429);
  assert.equal(sent.length, 1);
});

test("caps emails per recipient per day, across IPs and letter case", async () => {
  const { env, sent } = setup();
  for (let i = 0; i < PER_RECIPIENT_PER_DAY; i++) {
    assert.equal((await worker.fetch(post(ok, { ip: `198.51.100.${i}` }), env)).status, 200);
  }
  const res = await worker.fetch(post({ ...ok, email: "PERSON@example.com" }, { ip: "192.0.2.99" }), env);
  assert.equal(res.status, 429);
  assert.equal(sent.length, PER_RECIPIENT_PER_DAY);
});

test("rejects bad input before sending", async () => {
  const { env, sent } = setup();
  assert.equal((await worker.fetch(post({ ...ok, email: "nope" }), env)).status, 400);
  assert.equal((await worker.fetch(post(ok, { type: "text/plain" }), env)).status, 415);
  assert.equal((await worker.fetch(post({ ...ok, pad: "x".repeat(5000) }), env)).status, 413);
  assert.equal(sent.length, 0);
});

test("customizes email subject and instructions when a camera model is provided", async () => {
  const { env, sent } = setup();
  
  // Pocket 4 Pro
  await worker.fetch(post({ ...ok, model: "Osmo Pocket 4 Pro" }), env);
  assert.equal(sent[0].subject, "Your Offload download for macOS · ready for Osmo Pocket 4 Pro");
  assert.ok(sent[0].html.includes("Configured for Osmo Pocket 4 Pro"));
  assert.ok(sent[0].html.includes("Power on your Pocket 4"));

  // Action 5 Pro
  await worker.fetch(post({ ...ok, email: "action@example.com", model: "Osmo Action 5 Pro" }), env);
  assert.equal(sent[1].subject, "Your Offload download for macOS · ready for Osmo Action 5 Pro");
  assert.ok(sent[1].html.includes("Power on your Osmo Action 5 Pro"));

  // Insta360 X5 (Relay)
  await worker.fetch(post({ ...ok, email: "insta@example.com", model: "Insta360 X5" }), env);
  assert.equal(sent[2].subject, "Your Offload download for macOS · Insta360 X5 relay");
  assert.ok(sent[2].html.includes("Because Insta360 X5 uses proprietary Wi-Fi"));

  // GoPro
  await worker.fetch(post({ ...ok, email: "gopro@example.com", model: "GoPro HERO12 Black" }), env);
  assert.equal(sent[3].subject, "Your Offload download for macOS · ready for GoPro HERO12 Black");
  assert.ok(sent[3].html.includes("Wireless Connections"));

  // HoverAir Versa
  await worker.fetch(post({ ...ok, email: "hover@example.com", model: "HoverAir Versa" }), env);
  assert.equal(sent[4].subject, "Your Offload download for macOS · ready for HoverAir Versa");
  assert.ok(sent[4].html.includes("keep it close to your computer with Wi-Fi enabled"));

  // Feiyu Pocket 3
  await worker.fetch(post({ ...ok, email: "feiyu@example.com", model: "Feiyu Pocket 3" }), env);
  assert.equal(sent[5].subject, "Your Offload download for macOS · ready for Feiyu Pocket 3");
  assert.ok(sent[5].html.includes("camera head attached or detached"));

  // AgfaPhoto Realishot
  await worker.fetch(post({ ...ok, email: "agfa@example.com", model: "AgfaPhoto Realishot" }), env);
  assert.equal(sent[6].subject, "Your Offload download for macOS · ready for AgfaPhoto Realishot");
  assert.ok(sent[6].html.includes("activate Wi-Fi mode on the camera"));

  // Header injection prevention: CRLF stripped
  await worker.fetch(post({ ...ok, email: "crlf@example.com", model: "Pocket 4\r\nBcc: evil@example.com\r\n" }), env);
  assert.ok(!sent[7].subject.includes("\r"));
  assert.ok(!sent[7].subject.includes("\n"));
  assert.ok(!sent[7].subject.includes("Bcc:"));
});
