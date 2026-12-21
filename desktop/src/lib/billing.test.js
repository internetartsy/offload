import { test } from "node:test";
import assert from "node:assert/strict";
import { planLines } from "./billing.js";

test("nothing loaded yet says nothing", () => {
  assert.equal(planLines(null, null), null);
});

test("an active licence is the paid plan, with its end date", () => {
  const l = planLines({ active: true, expires_at: "2027-03-01T00:00:00Z" }, null);
  assert.deepEqual([l.title, l.paid], ["Paid plan", true]);
  assert.match(l.detail, /2027-03-01/);
});

test("the free month counts its days down", () => {
  const l = planLines({ active: false }, { paid: false, trial: { active: true, days_left: 1 }, cap: null, used: null });
  assert.equal(l.title, "Free month");
  assert.match(l.detail, /1 more day,/);
});

test("after the free month the clips left show, never below zero", () => {
  assert.match(planLines({ active: false }, { trial: { active: false, days_left: 0 }, cap: 30, used: 12 }).detail, /^18 clips left this month, of 30\./);
  assert.match(planLines({ active: false }, { trial: null, cap: 30, used: 40 }).detail, /^0 clips left/);
});

test("without plan_state the licence alone decides", () => {
  assert.deepEqual(planLines({ active: false }, null), { title: "Free plan", detail: "", paid: false });
});

test("no line carries a price", () => {
  const all = [
    planLines({ active: true, expires_at: "2027-01-01" }, null),
    planLines({ active: false }, { trial: { active: true, days_left: 20 }, cap: 30 }),
    planLines({ active: false }, { cap: 30, used: 3 }),
  ];
  for (const l of all) assert.doesNotMatch(`${l.title} ${l.detail}`, /[$€£₹]|\bUSD\b|\bINR\b/);
});
