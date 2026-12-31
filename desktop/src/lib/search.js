// Search the camera's file list by name or shoot day (fuse.js), forgiving
// small typos: "dji 0042", "0042", "2026-12", "yesterday", "dec 20".
// Pure functions, so they test without a window: `npm run test:ui`.
import Fuse from "fuse.js";
import { dayLabel } from "./shootDays.js";

/** Words a file can be found by: its name, its shoot day and that day's label. */
function searchable(f, today) {
  const day = f.shoot_date || "";
  let long = "";
  if (day) {
    const [y, m, d] = day.split("-").map(Number);
    long = new Date(y, m - 1, d).toLocaleDateString("en", { day: "numeric", month: "short", year: "numeric" });
  }
  return { f, name: f.name || "", day, label: day ? `${dayLabel(day, today, "en")} ${long}` : "" };
}

/**
 * The files that match `query`, in their original order. An empty query
 * returns the list unchanged.
 * @param {Array<{name: string, shoot_date?: string}>} files
 * @param {string} query
 */
export function matchFiles(files, query, today = undefined) {
  const q = (query || "").trim();
  if (!q) return files;
  const rows = files.map((f) => searchable(f, today));
  // Exact text first (a date, a day's name, part of a file name): when that
  // finds something, it is what was meant.
  const needle = q.toLowerCase();
  const exact = rows.filter((r) => [r.name, r.day, r.label].some((v) => v.toLowerCase().includes(needle)));
  if (exact.length) return exact.map((r) => r.f);
  // Otherwise forgive a typo in the file name.
  const fuse = new Fuse(rows, { keys: ["name"], threshold: 0.3, ignoreLocation: true });
  const hits = new Set(fuse.search(q).map((r) => r.item.f));
  return files.filter((f) => hits.has(f));
}

/** True when a key press is aimed at a text field, so shortcuts leave it alone. */
export function typingIn(target) {
  if (!target || typeof target !== "object") return false;
  const tag = (target.tagName || "").toUpperCase();
  return tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT" || target.isContentEditable === true;
}
