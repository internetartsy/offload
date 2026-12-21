// Shapes a clip's GPS route ([{lat, lon, alt, unix}]) for the map.
// Pure functions, so they test without a window: `npm run test:ui`.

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
