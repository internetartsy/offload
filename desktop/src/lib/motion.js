// Motion for the screens: one place for durations and curves, so every
// element moves the same way (transform and opacity only, which the
// compositor runs at full frame rate). Svelte's transitions run on the Web
// Animations API, which the CSS reduced-motion rule in app.css can't reach,
// so they ask `ms()` for their duration and get 0 when the person asked the
// system for less motion.
import { quartOut, backOut } from "svelte/easing";

const query = typeof matchMedia === "function" ? matchMedia("(prefers-reduced-motion: reduce)") : null;

/** True when the system asks for reduced motion. */
export const reduced = () => query?.matches ?? false;

/** A duration, or 0 under reduced motion. */
export const ms = (n) => (reduced() ? 0 : n);

/** Quick (press, hover), base (enter), slow (a whole card). */
export const DURATION = { quick: 160, base: 240, slow: 320 };

/** Settle without bounce, for anything that enters or grows. */
export const settle = quartOut;
/** A small overshoot, for the one thing that should feel alive (a result arriving).
 * @public Kept for that one place, though nothing uses it yet. */
export const lift = backOut;

/** `fly` parameters for item `i` of a list that arrives together. */
export const rise = (i = 0, step = 45) => ({ y: 8, duration: ms(DURATION.base), delay: ms(i * step), easing: settle });
