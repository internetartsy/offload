// What motion and GPS data a copied clip carries, read on demand from Rust
// (telemetry-parser) and remembered for the session. Two reads at a time, so
// a long list doesn't hit the disk with dozens of reads at once.
import { api } from "./native.js";

const known = new Map();
const waiting = [];
let running = 0;
const MAX_AT_ONCE = 2;

function next() {
  while (running < MAX_AT_ONCE && waiting.length) {
    const { path, resolve } = waiting.shift();
    running++;
    api
      .clipTelemetry(path)
      .catch(() => null)
      .then((t) => {
        running--;
        resolve(t);
        next();
      });
  }
}

/** Telemetry for a saved clip: `{camera, model, has_gyro, gps_points, first_fix}` or null. */
export function telemetryOf(path) {
  if (!known.has(path)) {
    known.set(path, new Promise((resolve) => waiting.push({ path, resolve })));
    next();
  }
  return known.get(path);
}

/** Short labels for a row: "Gyro" when Gyroflow can stabilise it, "GPS" when it has fixes. */
export function telemetryTags(t) {
  if (!t) return [];
  return [t.has_gyro ? "Gyro" : null, t.gps_points > 0 ? "GPS" : null].filter(Boolean);
}
