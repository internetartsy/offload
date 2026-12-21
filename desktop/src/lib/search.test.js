import { test } from "node:test";
import assert from "node:assert/strict";
import { matchFiles, typingIn } from "./search.js";

const files = [
  { name: "DJI_20261220_0042_D.MP4", shoot_date: "2026-12-20" },
  { name: "DJI_20261219_0017_D.MP4", shoot_date: "2026-12-19" },
  { name: "GX010123.MP4", shoot_date: "2026-11-02" },
  { name: "notes.txt" },
];

test("an empty search keeps every file", () => {
  assert.equal(matchFiles(files, ""), files);
  assert.equal(matchFiles(files, "   "), files);
});

test("a clip is found by part of its name, in list order", () => {
  assert.deepEqual(matchFiles(files, "0042").map((f) => f.name), ["DJI_20261220_0042_D.MP4"]);
  assert.deepEqual(matchFiles(files, "gx0101").map((f) => f.name), ["GX010123.MP4"]);
});

test("a small typo still finds the clip", () => {
  assert.ok(matchFiles(files, "GX01O123").some((f) => f.name === "GX010123.MP4"));
});

test("a shoot day finds its clips, by date or by its label", () => {
  assert.deepEqual(matchFiles(files, "2026-12-19").map((f) => f.name), ["DJI_20261219_0017_D.MP4"]);
  assert.deepEqual(matchFiles(files, "Yesterday", "2026-12-20").map((f) => f.name), ["DJI_20261219_0017_D.MP4"]);
  assert.ok(matchFiles(files, "2 Nov").some((f) => f.name === "GX010123.MP4"));
});

test("nothing matches nonsense", () => {
  assert.deepEqual(matchFiles(files, "zzzzqqq"), []);
});

test("shortcuts stay out of text fields", () => {
  assert.equal(typingIn({ tagName: "input" }), true);
  assert.equal(typingIn({ tagName: "TEXTAREA" }), true);
  assert.equal(typingIn({ tagName: "DIV", isContentEditable: true }), true);
  assert.equal(typingIn({ tagName: "BUTTON" }), false);
  assert.equal(typingIn(null), false);
});
