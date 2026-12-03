// Where the next clip lands, as the parts of a path, for the folder layout the
// engine uses (`SortMode` in camera/job). One place, so Settings and the save
// dialog can't show different answers.

/** The four layouts, as the engine names them. */
export const MODES = ["by_date_and_quality", "by_quality", "by_date", "flat"];

/** The layout in a settings answer. The engine always sends `sort_mode`; the
 *  fallback only covers an answer from before it did. */
export function modeOf(settings) {
  if (MODES.includes(settings?.sort_mode)) return settings.sort_mode;
  return settings?.sort_by_quality === false ? "flat" : "by_date_and_quality";
}

/** Today as YYYY-MM-DD in local time: the folder a clip shot today gets. */
export function today(now = new Date()) {
  const pad = (n) => String(n).padStart(2, "0");
  return `${now.getFullYear()}-${pad(now.getMonth() + 1)}-${pad(now.getDate())}`;
}

/**
 * The path a clip shot today would get: the save folder as shown, then the
 * day folder and/or the quality folder the layout adds, then the file.
 * The day comes from the clip's name or the camera's clock; quality from
 * the clip itself, so the example quality is just that, an example.
 */
export function landing(folder, mode, { day = today(), quality = "4K 60fps Landscape", file = "DJI_0001.MP4" } = {}) {
  const byDay = mode === "by_date" || mode === "by_date_and_quality";
  const byQuality = mode === "by_quality" || mode === "by_date_and_quality";
  return [folder || "~/Movies/Offload", ...(byDay ? [day] : []), ...(byQuality ? [quality] : []), file];
}
