import { test } from "node:test";
import assert from "node:assert/strict";
import { telemetryTags } from "./telemetry.js";

test("a clip with no telemetry gets no tags", () => {
  assert.deepEqual(telemetryTags(null), []);
  assert.deepEqual(telemetryTags({ has_gyro: false, gps_points: 0 }), []);
});

test("gyro and GPS are named only when present", () => {
  assert.deepEqual(telemetryTags({ has_gyro: true, gps_points: 0 }), ["Gyro"]);
  assert.deepEqual(telemetryTags({ has_gyro: true, gps_points: 12 }), ["Gyro", "GPS"]);
});
