import test from "node:test";
import assert from "node:assert/strict";
import { dayLabel, groupByDay, localDay } from "./shootDays.js";

// Fixed "today" (a Sunday) and locale, so the tests don't depend on the clock.
const TODAY = "2026-10-25";
const L = "en-GB";
const f = (name, shoot_date) => ({ name, path: `DCIM/${name}`, shoot_date });

test("days near today read as words", () => {
  assert.equal(dayLabel("2026-10-25", TODAY, L), "Today");
  assert.equal(dayLabel("2026-10-24", TODAY, L), "Yesterday");
  assert.equal(dayLabel("2026-10-21", TODAY, L), "Wednesday");
  assert.equal(dayLabel("2026-10-19", TODAY, L), "Monday"); // 6 days ago: still this week
});

test("older days read as dates, with the year only when it differs", () => {
  assert.equal(dayLabel("2026-10-18", TODAY, L), "Sun 18 Oct"); // exactly a week ago
  assert.equal(dayLabel("2025-12-31", TODAY, L), "31 Dec 2025");
  assert.equal(dayLabel(null, TODAY, L), "No date");
});

test("a date after today (a camera clock set ahead) is shown as a date, not a weekday", () => {
  assert.equal(dayLabel("2026-10-27", TODAY, L), "Tue 27 Oct");
});

test("groups run newest first, keep the camera's order inside a day, and put undated files last", () => {
  const files = [
    f("A.MP4", "2026-10-24"),
    f("B.MP4", "2026-10-25"),
    f("C.MP4", null),
    f("D.MP4", "2026-10-24"),
    f("E.MP4", "2026-10-25"),
  ];
  const groups = groupByDay(files, TODAY, L);
  assert.deepEqual(
    groups.map((g) => [g.label, g.files.map((x) => x.name)]),
    [
      ["Today", ["B.MP4", "E.MP4"]],
      ["Yesterday", ["A.MP4", "D.MP4"]],
      ["No date", ["C.MP4"]],
    ],
  );
  assert.deepEqual(groups.map((g) => g.key), ["2026-10-25", "2026-10-24", "none"]);
});

test("a card with no dated files is not grouped at all", () => {
  const files = [f("CLIP0001.MP4", null), f("CLIP0002.MP4", undefined)];
  assert.deepEqual(groupByDay(files, TODAY, L), [{ key: "all", label: null, files }]);
});

test("an empty list gives one empty, ungrouped group", () => {
  assert.deepEqual(groupByDay([], TODAY, L), [{ key: "all", label: null, files: [] }]);
});

test("localDay uses local time", () => {
  assert.equal(localDay(new Date(2026, 0, 5, 23, 59)), "2026-01-05");
});
