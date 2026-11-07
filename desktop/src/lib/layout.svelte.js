// The window's size, in one place.
//
// Offload's layout follows the room it has, not the device it runs on: an 11"
// iPad upright and a half-width desktop window get the same single column,
// and the same iPad on its side gets the same layout as a MacBook. That keeps
// one set of screens for five platforms. `tablets.js` holds the widths and
// which device lands where; this keeps the current answer up to date and puts
// it on `<html>` so the stylesheet can use it without a component listening
// for resizes.

import { layoutFor, tapTarget } from "./tablets.js";
import { os } from "./platform.js";

class Viewport {
  width = $state(typeof window === "undefined" ? 1040 : window.innerWidth);
  height = $state(typeof window === "undefined" ? 760 : window.innerHeight);

  /** "compact", "regular" or "wide" — see `tablets.js`. */
  layout = $derived(layoutFor(this.width, this.height));
  /**
   * The content column's width. `wide` keeps the 768 px the window has always
   * had; anything narrower — a tablet upright, a split view — uses all the
   * room it has, since there is none to give away.
   */
  columnMax = $derived(this.layout === "wide" ? 768 : this.width);

  constructor() {
    if (typeof window === "undefined") return;
    const measure = () => {
      this.width = window.innerWidth;
      this.height = window.innerHeight;
      // The stylesheet reads both: `[data-layout]` for spacing and column
      // counts, `--tap` for the platform's smallest tap target.
      document.documentElement.dataset.layout = this.layout;
      document.documentElement.style.setProperty("--tap", `${tapTarget(os)}px`);
    };
    measure();
    window.addEventListener("resize", measure);
    // A tablet turning over fires resize late on iPadOS; the orientation
    // change is the earlier signal.
    window.addEventListener("orientationchange", measure);
  }
}

export const viewport = new Viewport();
