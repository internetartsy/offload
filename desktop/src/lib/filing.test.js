// node --test src/lib/*.test.js (npm run test:ui)
import { test } from "node:test";
import assert from "node:assert/strict";
import { landing, modeOf, today } from "./filing.js";

test("each layout adds exactly its folders", () => {
  const opts = { day: "2026-11-24", quality: "4K 60fps Landscape", file: "A.MP4" };
  assert.deepEqual(landing("~/Movies/Offload", "by_date_and_quality", opts), ["~/Movies/Offload", "2026-11-24", "4K 60fps Landscape", "A.MP4"]);
  assert.deepEqual(landing("~/Movies/Offload", "by_date", opts), ["~/Movies/Offload", "2026-11-24", "A.MP4"]);
  assert.deepEqual(landing("~/Movies/Offload", "by_quality", opts), ["~/Movies/Offload", "4K 60fps Landscape", "A.MP4"]);
  assert.deepEqual(landing("~/Movies/Offload", "flat", opts), ["~/Movies/Offload", "A.MP4"]);
  assert.equal(landing("", "flat", opts)[0], "~/Movies/Offload", "a folder is always shown");
});

test("the layout comes from sort_mode, with one fallback for old answers", () => {
  assert.equal(modeOf({ sort_mode: "by_quality" }), "by_quality");
  assert.equal(modeOf({ sort_mode: "nonsense", sort_by_quality: false }), "flat");
  assert.equal(modeOf({}), "by_date_and_quality");
  assert.equal(modeOf(null), "by_date_and_quality");
});

test("today is the local calendar day", () => {
  assert.equal(today(new Date(2026, 0, 5, 23, 59)), "2026-01-05");
});
