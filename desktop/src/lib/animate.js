// Lists that gain and lose items (cloud destinations) animate the change with
// AutoAnimate, in the same duration and curve as the rest of the app. Under
// reduced motion the list just changes, like every other motion in motion.js.
import autoAnimate from "@formkit/auto-animate";
import { DURATION, reduced } from "./motion.js";

/** Svelte action: `<ul use:animateList>`. */
export function animateList(node) {
  if (reduced()) return;
  const controller = autoAnimate(node, { duration: DURATION.base, easing: "cubic-bezier(0.25, 1, 0.5, 1)" });
  return { destroy: () => controller.disable() };
}
