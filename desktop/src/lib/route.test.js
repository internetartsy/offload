import { test } from "node:test";
import assert from "node:assert/strict";
import { describeStats, routeBounds, routeLine, routeStats } from "./route.js";

const route = [
  { lat: 13.08, lon: 80.27, alt: 6, unix: 1 },
  { lat: 13.1, lon: 80.3, alt: 7, unix: 2 },
];

test("the line puts longitude first", () => {
  assert.deepEqual(routeLine(route).geometry.coordinates, [
    [80.27, 13.08],
    [80.3, 13.1],
  ]);
});

test("the bounds wrap the route", () => {
  assert.deepEqual(routeBounds(route), [
    [80.27, 13.08],
    [80.3, 13.1],
  ]);
});

test("a clip shot standing still still gets a map area", () => {
  const [[w, s], [e, n]] = routeBounds([route[0], route[0]]);
  assert.ok(e > w && n > s);
});

test("the distance is along the route and the time from first to last point", () => {
  // About 1.1 km apart in latitude near Chennai, ten minutes apart.
  const { km, seconds } = routeStats([
    { lat: 13.08, lon: 80.27, alt: 6, unix: 1000 },
    { lat: 13.09, lon: 80.27, alt: 60, unix: 1600 },
  ]);
  assert.ok(km > 1.0 && km < 1.2, `km ${km}`);
  assert.equal(seconds, 600);
  assert.deepEqual(routeStats([route[0]]), { km: 0, seconds: 0 });
});

test("the summary reads in metres, kilometres, minutes and hours", () => {
  assert.equal(describeStats({ km: 0.35, seconds: 45 }), "350 m in 45 s");
  assert.equal(describeStats({ km: 2.44, seconds: 720 }), "2.4 km in 12 min");
  assert.equal(describeStats({ km: 31.6, seconds: 5400 }), "32 km in 1 h 30 min");
  assert.equal(describeStats({ km: 5, seconds: 3600 }), "5.0 km in 1 h");
  assert.equal(describeStats({ km: 1.2, seconds: 0 }), "1.2 km");
  assert.equal(describeStats({ km: 0.001, seconds: 60 }), "");
});
