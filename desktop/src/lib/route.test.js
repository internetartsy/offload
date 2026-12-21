import { test } from "node:test";
import assert from "node:assert/strict";
import { routeBounds, routeLine } from "./route.js";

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
