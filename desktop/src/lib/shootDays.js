// Group the camera's files by the day they were shot, for the chooser.
// The day comes from the engine's `shoot_date` ("YYYY-MM-DD", read from the
// camera's own file name and so in the camera's local time); files without
// one go last, under "No date". Pure functions, so they test without a window:
// `npm run test:js`.

/** "YYYY-MM-DD" for a Date, in local time. */
export function localDay(date) {
  const p = (n) => String(n).padStart(2, "0");
  return `${date.getFullYear()}-${p(date.getMonth() + 1)}-${p(date.getDate())}`;
}

/** Whole days from `a` back to `b`, both "YYYY-MM-DD". UTC, so daylight-saving changes don't shift it. */
function daysBetween(a, b) {
  const utc = (d) => {
    const [y, m, day] = d.split("-").map(Number);
    return Date.UTC(y, m - 1, day);
  };
  return Math.round((utc(a) - utc(b)) / 86_400_000);
}

/**
 * A short name for a shoot day: Today, Yesterday, the weekday within the
 * last week, else the date (with the year only when it isn't this year).
 */
export function dayLabel(day, today = localDay(new Date()), locale = undefined) {
  if (!day) return "No date";
  const ago = daysBetween(today, day);
  if (ago === 0) return "Today";
  if (ago === 1) return "Yesterday";
  const [y, m, d] = day.split("-").map(Number);
  const date = new Date(y, m - 1, d);
  if (ago > 1 && ago < 7) return date.toLocaleDateString(locale, { weekday: "long" });
  const sameYear = y === Number(today.slice(0, 4));
  return date.toLocaleDateString(locale, {
    weekday: sameYear ? "short" : undefined,
    day: "numeric",
    month: "short",
    year: sameYear ? undefined : "numeric",
  });
}

/**
 * Files grouped by shoot day, newest day first, keeping the camera's order
 * inside a day. Returns `[{ key, label, files }]`. When no file carries a
 * date the list is not grouped: one group with `label: null`.
 */
export function groupByDay(files, today = localDay(new Date()), locale = undefined) {
  if (!files.some((f) => f.shoot_date)) return [{ key: "all", label: null, files }];
  const byDay = new Map();
  for (const f of files) {
    const key = f.shoot_date || "";
    if (!byDay.has(key)) byDay.set(key, []);
    byDay.get(key).push(f);
  }
  return [...byDay.entries()]
    .sort(([a], [b]) => (a === "" ? 1 : b === "" ? -1 : b.localeCompare(a)))
    .map(([key, list]) => ({ key: key || "none", label: dayLabel(key, today, locale), files: list }));
}
