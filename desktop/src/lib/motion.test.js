import { test } from "node:test";
import assert from "node:assert/strict";
import { ms, rise, DURATION } from "./motion.js";

test("durations pass through when motion is allowed (no matchMedia in node)", () => {
  assert.equal(ms(240), 240);
  assert.deepEqual([rise(2).delay, rise(2).duration, rise(0).y], [90, DURATION.base, 8]);
});
