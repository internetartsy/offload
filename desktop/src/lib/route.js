// Shapes a clip's GPS route ([{lat, lon, alt, unix}]) for the map.
// Pure functions, so they test without a window: `npm run test:ui`.

import length from "@turf/length";

/** The route as a GeoJSON line (longitude first, as GeoJSON wants). */
export function routeLine(route) {
  return {
    type: "Feature",
    properties: {},
    geometry: { type: "LineString", coordinates: route.map((p) => [p.lon, p.lat]) },
  };
}

/**
 * [[west, south], [east, north]] around the route, widened a little for a single spot.
 * @returns {[[number, number], [number, number]]}
 */
export function routeBounds(route) {
  let [w, s, e, n] = [Infinity, Infinity, -Infinity, -Infinity];
  for (const p of route) {
    w = Math.min(w, p.lon);
    e = Math.max(e, p.lon);
    s = Math.min(s, p.lat);
    n = Math.max(n, p.lat);
  }
  const pad = 0.002;
  if (e - w < pad) [w, e] = [w - pad, e + pad];
  if (n - s < pad) [s, n] = [s - pad, n + pad];
  return [
    [w, s],
    [e, n],
  ];
}

/**
 * How far the route goes and for how long: `{ km, seconds }`. Distance is
 * along the ground (turf), so GPS height changes don't count; seconds come
 * from the first and last point's time, 0 when the times are missing.
 */
export function routeStats(route) {
  if (route.length < 2) return { km: 0, seconds: 0 };
  const km = length(routeLine(route), { units: "kilometers" });
  const [first, last] = [route[0].unix, route[route.length - 1].unix];
  const seconds = Number.isFinite(first) && Number.isFinite(last) && last > first ? last - first : 0;
  return { km, seconds };
}

/** "2.4 km in 12 min", "350 m in 45 s", or "" for a route that doesn't move. */
export function describeStats({ km, seconds }) {
  if (km < 0.01) return "";
  const far = km < 1 ? `${Math.round(km * 1000)} m` : `${km < 10 ? km.toFixed(1) : Math.round(km)} km`;
  if (!seconds) return far;
  const minutes = Math.round((seconds % 3600) / 60);
  const hours = `${Math.floor(seconds / 3600)} h${minutes ? ` ${minutes} min` : ""}`;
  const long = seconds < 60 ? `${Math.round(seconds)} s` : seconds < 3600 ? `${Math.round(seconds / 60)} min` : hours;
  return `${far} in ${long}`;
}
