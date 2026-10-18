// The site's motion layer: Lenis for smooth scrolling, GSAP ScrollTrigger for
// everything tied to scroll position. Every effect is progressive: the page
// reads complete with JavaScript off or with reduced motion on, and the
// actions below only animate *from* a hidden state once they know they can.

import { gsap } from "gsap";
import { ScrollTrigger } from "gsap/ScrollTrigger";
import Lenis from "lenis";

gsap.registerPlugin(ScrollTrigger);

export { gsap, ScrollTrigger };

export const reduced = () =>
  typeof window !== "undefined" && window.matchMedia("(prefers-reduced-motion: reduce)").matches;

let lenis;

/** Smooth scrolling, driven by GSAP's ticker so pinned sections never jitter. */
export function startSmoothScroll() {
  if (reduced() || lenis) return;
  lenis = new Lenis({ duration: 1.1, smoothWheel: true });
  lenis.on("scroll", ScrollTrigger.update);
  gsap.ticker.add((t) => lenis.raf(t * 1000));
  gsap.ticker.lagSmoothing(0);

  // In-page links (#pricing, #download …) glide instead of jumping.
  document.addEventListener("click", (e) => {
    const a = e.target.closest?.('a[href^="#"]');
    if (!a) return;
    const id = a.getAttribute("href");
    const target = id === "#top" ? 0 : document.querySelector(id);
    if (target === null) return;
    e.preventDefault();
    lenis.scrollTo(target, { offset: id === "#top" ? 0 : -72 });
    history.replaceState(null, "", id);
  });
}

/**
 * Svelte action: fade and lift an element in as it enters the viewport.
 * `use:reveal={{ delay: 0.1, y: 40 }}`; children marked `data-stagger` follow
 * one after another.
 */
export function reveal(node, { delay = 0, y = 36, stagger = 0.08 } = {}) {
  if (reduced()) return;
  const items = node.querySelectorAll("[data-stagger]");
  const targets = items.length ? items : node;
  const tween = gsap.from(targets, {
    autoAlpha: 0,
    y,
    duration: 1,
    delay,
    stagger,
    ease: "power3.out",
    scrollTrigger: { trigger: node, start: "top 85%", once: true },
  });
  return { destroy: () => { tween.scrollTrigger?.kill(); tween.kill(); } };
}

/**
 * Svelte action: count a number up when it scrolls into view. Reads the
 * element's own text ("37 MB/s", "15 s") and keeps the unit.
 */
export function countUp(node) {
  const m = node.textContent.match(/^([\d.]+)(.*)$/);
  if (!m || reduced()) return;
  const end = parseFloat(m[1]);
  const decimals = (m[1].split(".")[1] || "").length;
  const state = { v: 0 };
  node.textContent = (0).toFixed(decimals) + m[2];
  const tween = gsap.to(state, {
    v: end,
    duration: 1.6,
    ease: "power2.out",
    onUpdate: () => (node.textContent = state.v.toFixed(decimals) + m[2]),
    scrollTrigger: { trigger: node, start: "top 90%", once: true },
  });
  return { destroy: () => { tween.scrollTrigger?.kill(); tween.kill(); } };
}
