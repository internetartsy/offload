// The tablets Offload is built for, and the room each one gives the window.
//
// Offload lays out by the width the system reports in CSS pixels — points on
// iPadOS, dp on Android — not by the panel's pixel count: a 2360 × 1640 panel
// at 2× is an 1180 × 820 window, which is why an 11" iPad and a 13" MacBook
// want nearly the same layout. The lists below are the devices the app is
// tested against; an unlisted tablet still works, it just falls into the
// nearest layout by width.

/** iPads that run iPadOS 16 or later, portrait size in points. */
export const ipads = [
  { name: 'iPad Pro 13"', points: [1032, 1376], scale: 2 },
  { name: 'iPad Pro 12.9"', points: [1024, 1366], scale: 2 },
  { name: 'iPad Air 13"', points: [1024, 1366], scale: 2 },
  { name: 'iPad Pro 11"', points: [834, 1210], scale: 2 },
  { name: 'iPad Air 11"', points: [820, 1180], scale: 2 },
  { name: "iPad (10th gen and later)", points: [820, 1180], scale: 2 },
  { name: "iPad (9th gen)", points: [810, 1080], scale: 2 },
  { name: 'iPad mini 8.3"', points: [744, 1133], scale: 2 },
];

// Android reports a tablet's size as its smallest width in dp, which is also
// how its own resource buckets work (sw600dp, sw720dp, sw840dp). Panels of the
// same inch size differ in density, so the bucket is the honest unit: a 7"
// tablet is sw600dp whatever its pixel count.
/** @public The tested Android list, kept beside the iPad list as reference. */
export const androidTablets = [
  { name: 'Large tablets, 12–15"', bucket: "sw840dp", example: "Galaxy Tab S9/S10 Ultra, Pixel Tablet in landscape" },
  { name: 'Standard tablets, 10–11"', bucket: "sw720dp", example: "Galaxy Tab S9/S10, Pixel Tablet, Lenovo Tab P12" },
  { name: 'Small tablets, 7–9"', bucket: "sw600dp", example: "Galaxy Tab A9, Lenovo Tab M9" },
];

/** The smallest Android tablet Offload lays out for; below this it is a phone. */
export const minAndroidWidth = 600;

/**
 * The three layouts. `wide` goes by the window's width, so a tablet on its
 * side gets the full layout; below that the choice goes by the shorter side,
 * so a narrow split view stays `compact` whichever way the tablet is held.
 * - `compact` — a phone, or a tablet in a narrow split view: one column,
 *   nothing optional.
 * - `regular` — a tablet upright: one column with tablet-sized targets.
 * - `wide` — a tablet on its side, or any desktop window: the full layout.
 * @public The names `layoutFor` returns, listed for reference.
 */
export const layouts = ["compact", "regular", "wide"];

/** Where `regular` starts, matching iPad mini portrait (744 pt) and sw600dp. */
export const REGULAR_FROM = 600;
/** Where `wide` starts: an 11" iPad on its side, and the desktop window's own width. */
export const WIDE_FROM = 1024;

/** The layout for a window: `wide` on its width, the other two on its shorter side. */
export function layoutFor(width, height = Infinity) {
  const shorter = Math.min(width, height);
  if (width >= WIDE_FROM) return "wide";
  if (shorter >= REGULAR_FROM) return "regular";
  return "compact";
}

/**
 * The smallest tap target this platform's guidelines ask for, in CSS pixels:
 * 44 pt on iPadOS, 48 dp on Android. A mouse needs no minimum, so a desktop
 * window keeps the tighter rows it already has.
 */
export function tapTarget(os) {
  if (os === "ios") return 44;
  if (os === "android") return 48;
  return 0;
}

/** The listed tablets whose upright width lands in `layout`. */
export function ipadsIn(layout) {
  return ipads.filter((p) => layoutFor(p.points[0], p.points[1]) === layout);
}
