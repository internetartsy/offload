import { test } from "node:test";
import assert from "node:assert/strict";
import { track, payload, EVENTS } from "./usage.js";

test("nothing is sent while sharing is off", async () => {
  let calls = 0;
  const sent = await track("app_opened", { enabled: false, send: () => calls++ });
  assert.equal(sent, false);
  assert.equal(calls, 0);
});

test("nothing is sent before the Umami site is set, even when on", async () => {
  let calls = 0;
  assert.equal(await track("app_opened", { enabled: true, send: () => calls++ }), false);
  assert.equal(calls, 0);
});

test("an event sends only its name, the version and the system", () => {
  const body = payload("copy_finished", { version: "2.1.0", os: "macos" });
  assert.deepEqual(Object.keys(body.payload.data), ["version", "os"]);
  assert.equal(body.payload.name, "copy_finished");
  assert.ok(EVENTS.includes("copy_finished"));
});
