// Run with `npm run test:ui` (node --test, no test runner to install).
import { test } from "node:test";
import assert from "node:assert/strict";

import { ipads, ipadsIn, layoutFor, minAndroidWidth, REGULAR_FROM, tapTarget, WIDE_FROM } from "./tablets.js";

test("a rotation never drops an iPad below its upright layout", () => {
  for (const { name, points } of ipads) {
    const [w, h] = points;
    const upright = layoutFor(w, h);
    const sideways = layoutFor(h, w);
    // An iPad on its side is always at least as roomy as upright, and never
    // drops to compact: the shorter side is the one that decides.
    assert.notEqual(upright, "compact", `${name} upright`);
    assert.equal(sideways, "wide", `${name} on its side`);
  }
});

test("the big iPads are wide upright and the rest are regular", () => {
  assert.deepEqual(
    ipadsIn("wide").map((p) => p.name),
    ['iPad Pro 13"', 'iPad Pro 12.9"', 'iPad Air 13"'],
  );
  assert.equal(ipadsIn("compact").length, 0);
  assert.equal(ipadsIn("regular").length, ipads.length - 3);
});

test("a phone and a narrow split view are compact", () => {
  assert.equal(layoutFor(390, 844), "compact"); // a phone upright
  assert.equal(layoutFor(507, 1133), "compact"); // an iPad mini in a narrow split view
  assert.equal(layoutFor(minAndroidWidth, 960), "regular"); // the smallest tablet
});

test("the boundaries are the width they say they are", () => {
  assert.equal(layoutFor(REGULAR_FROM - 1, 2000), "compact");
  assert.equal(layoutFor(REGULAR_FROM, 2000), "regular");
  assert.equal(layoutFor(WIDE_FROM - 1, 2000), "regular");
  assert.equal(layoutFor(WIDE_FROM, 2000), "wide");
  // A desktop window is wide whatever its height, and the engine's default
  // window (1040 x 760) is one.
  assert.equal(layoutFor(1040, 760), "wide");
  // Resized narrow, it gets the tablet layout rather than a broken desktop one.
  assert.equal(layoutFor(640, 540), "compact");
});

test("each platform's own tap-target floor, and none on a desktop", () => {
  assert.equal(tapTarget("ios"), 44);
  assert.equal(tapTarget("android"), 48);
  for (const desktop of ["macos", "windows", "linux"]) assert.equal(tapTarget(desktop), 0);
});
