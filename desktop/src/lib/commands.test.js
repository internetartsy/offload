// Run with `npm run test:ui` (node --test, no test runner to install).
import { test } from "node:test";
import assert from "node:assert/strict";

import { commands, GROUPS } from "./commands.js";

test("every command has a unique id, a label and a known group", () => {
  const list = commands();
  assert.equal(new Set(list.map((c) => c.id)).size, list.length);
  for (const c of list) {
    assert.ok(c.label, c.id);
    assert.ok(GROUPS.includes(c.group), c.id);
  }
});

test("every Settings group can be reached from the palette", () => {
  const ids = commands().filter((c) => c.group === "Settings").map((c) => c.id);
  assert.deepEqual(ids, [
    "settings-general",
    "settings-notifications",
    "settings-where",
    "settings-cloud",
    "settings-apps",
    "settings-billing",
    "settings-storage",
    "settings-about",
  ]);
});

test("a running copy leaves out finding a camera", () => {
  assert.ok(commands().some((c) => c.id === "find-camera"));
  assert.ok(!commands({ busy: true }).some((c) => c.id === "find-camera"));
});
