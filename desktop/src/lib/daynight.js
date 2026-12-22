// Appearance follows the clock: light from 07:00, dark from 19:00. The
// toolbar button flips it by hand, and that choice holds until the next
// change-over, when the clock takes over again.
import { mode, setMode } from "mode-watcher";

export const LIGHT_FROM = 7;
export const DARK_FROM = 19;
const KEY = "offload-appearance-override-until";

/** "light" or "dark" for a moment in local time. */
export function byClock(now = new Date()) {
  const h = now.getHours();
  return h >= LIGHT_FROM && h < DARK_FROM ? "light" : "dark";
}

/** The next 07:00 or 19:00 after `now`. */
export function nextChange(now = new Date()) {
  const at = new Date(now);
  at.setMinutes(0, 0, 0);
  const h = now.getHours();
  if (h < LIGHT_FROM) at.setHours(LIGHT_FROM);
  else if (h < DARK_FROM) at.setHours(DARK_FROM);
  else {
    at.setDate(at.getDate() + 1);
    at.setHours(LIGHT_FROM);
  }
  return at;
}

function overrideUntil() {
  try {
    return Number(localStorage.getItem(KEY)) || 0;
  } catch {
    return 0;
  }
}

/** Apply the clock unless a hand-picked appearance is still in force. */
export function applyAppearance(now = new Date()) {
  if (now.getTime() < overrideUntil()) return;
  try {
    localStorage.removeItem(KEY);
  } catch {
    // storage switched off: the clock still decides
  }
  if (mode.current !== byClock(now)) setMode(byClock(now));
}

/** The toolbar button: flip now, hold it until the next change-over. */
export function flipAppearance(now = new Date()) {
  setMode(mode.current === "dark" ? "light" : "dark");
  try {
    localStorage.setItem(KEY, String(nextChange(now).getTime()));
  } catch {
    // storage switched off: the clock still decides
  }
}

/** Start following the clock; re-checks every minute and when the window wakes. */
export function followClock() {
  applyAppearance();
  const tick = () => applyAppearance();
  const timer = setInterval(tick, 60 * 1000);
  document.addEventListener("visibilitychange", tick);
  return () => {
    clearInterval(timer);
    document.removeEventListener("visibilitychange", tick);
  };
}
