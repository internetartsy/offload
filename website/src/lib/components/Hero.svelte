<script>
  /**
   * Opening: the headline rises in word by word, then the app window, tilted
   * back like a laptop lid, opens flat and grows as you scroll into the page.
   * The window copies clips on a loop so the product is moving from the
   * first second.
   */
  import { onMount } from "svelte";
  import Button from "./Button.svelte";
  import AppWindow from "./AppWindow.svelte";
  import { hero, proof } from "../content.js";
  import { gsap, reduced, countUp } from "../motion.js";
  import { Download, ArrowDown } from "@lucide/svelte";

  let root, stage, device;
  let p = $state(0.35);

  const words = hero.lead.split(" ");

  onMount(() => {
    // The window keeps copying: progress loops 0 → 1, rests on "Done", repeats.
    const loop = { v: 0.2 };
    const copy = gsap.to(loop, {
      v: 1, duration: 9, ease: "none", repeat: -1, repeatDelay: 1.6,
      onUpdate: () => (p = loop.v),
    });
    if (reduced()) { copy.progress(0.6).pause(); return () => copy.kill(); }

    const ctx = gsap.context(() => {
      gsap.timeline({ defaults: { ease: "power4.out" } })
        .from(".w", { yPercent: 110, duration: 1.1, stagger: 0.045 })
        .from(".end, .sub, .cta, .tag", { autoAlpha: 0, y: 18, duration: 0.9, stagger: 0.08 }, "-=0.7")
        .from(device, { autoAlpha: 0, y: 80, duration: 1.4 }, "-=0.8");

      // Lid opens: tilted back and smaller → flat and full size.
      gsap.fromTo(device,
        { rotateX: 26, scale: 0.86, y: 0 },
        {
          rotateX: 0, scale: 1, ease: "none",
          scrollTrigger: { trigger: stage, start: "top bottom", end: "top 10%", scrub: 0.6 },
        });
      // The orb drifts slower than the page, so it reads as sitting further back.
      gsap.to(".orb", {
        yPercent: 22, ease: "none",
        scrollTrigger: { trigger: root, start: "top top", end: "bottom top", scrub: true },
      });
      // The glow under it fades in as it lands.
      gsap.fromTo(".glow", { opacity: 0.2, scale: 0.7 }, {
        opacity: 1, scale: 1, ease: "none",
        scrollTrigger: { trigger: stage, start: "top bottom", end: "top 10%", scrub: true },
      });
    }, root);
    return () => { ctx.revert(); copy.kill(); };
  });
</script>

<section class="hero" id="top" bind:this={root}>
  <div class="orb" aria-hidden="true"></div>
  <div class="wrap inner">
    <span class="tag"><span class="dot"></span>{hero.tag}</span>
    <h1 aria-label={hero.lead}>
      <span class="headline" aria-hidden="true">
        {#each words as w}<span class="mask"><span class="w">{w}</span></span>{" "}{/each}
      </span>
      <span class="end">{hero.leadEnd}</span>
    </h1>
    <p class="sub">{hero.sub}</p>
    <div class="cta">
      <Button href="#download"><Download size={16} aria-hidden="true" /> Download for Mac</Button>
      <a class="more" href="#how">See how it works <ArrowDown size={14} aria-hidden="true" /></a>
    </div>
  </div>

  <div class="stage" bind:this={stage}>
    <div class="glow" aria-hidden="true"></div>
    <div class="device" bind:this={device}><AppWindow scene={3} {p} /></div>
  </div>

  <div class="wrap">
    <ul class="proof" aria-label="Measured on a live camera">
      {#each proof as item}
        <li><strong use:countUp>{item.value}</strong><span>{item.label}</span></li>
      {/each}
    </ul>
  </div>
</section>

<style>
  /* A lit sphere with no 3D library: the highlight and the shadow are
     radial gradients whose centres are registered properties, so the
     browser animates them on its own and the ball seems to turn. */
  @property --ox { syntax: "<percentage>"; inherits: false; initial-value: 34%; }
  @property --oy { syntax: "<percentage>"; inherits: false; initial-value: 28%; }

  .orb {
    --d: clamp(280px, 36vw, 520px);
    position: absolute; z-index: 0; left: 50%; top: -34px; width: var(--d); aspect-ratio: 1;
    translate: -50% 0; border-radius: 50%; pointer-events: none; opacity: 0.78; will-change: transform;
    background:
      /* specular: the point of light that travels as the ball turns */
      radial-gradient(circle at var(--ox) var(--oy), rgb(255 255 255 / 0.92) 0, rgb(255 240 236 / 0.3) 11%, transparent 30%),
      /* terminator: the far side falls away, opposite the light */
      radial-gradient(circle at calc(190% - var(--ox) * 1.8) calc(180% - var(--oy) * 1.8), rgb(88 8 4 / 0.62) 0, rgb(150 26 18 / 0.3) 46%, transparent 74%),
      /* the body of the ball, deeper than the sky so it stands off it */
      radial-gradient(circle at 40% 34%, rgb(255 190 178) 0%, rgb(232 78 64) 54%, rgb(178 34 26) 100%);
    /* a defined edge, feathered just enough to lose the aliasing */
    mask-image: radial-gradient(closest-side, #000 88%, transparent 100%);
    animation: turn 16s ease-in-out infinite;
  }
  @keyframes turn {
    0%, 100% { --ox: 34%; --oy: 28%; }
    33% { --ox: 66%; --oy: 38%; }
    66% { --ox: 48%; --oy: 22%; }
  }

  .hero {
    padding-block: 150px 24px; text-align: center; overflow: hidden; position: relative;
    background:
      radial-gradient(120% 70% at 50% 0%, var(--sky-1) 0%, var(--sky-2) 35%, var(--sky-3) 62%, transparent 82%);
  }
  .inner { position: relative; z-index: 1; display: grid; justify-items: center; gap: 22px; }
  .tag {
    display: inline-flex; align-items: center; gap: 8px; font: 500 13px var(--font);
    background: color-mix(in srgb, var(--bg) 72%, transparent); color: var(--text);
    padding: 7px 15px; border-radius: 999px; backdrop-filter: blur(8px);
  }
  .dot { width: 8px; height: 8px; border-radius: 50%; background: var(--rec); animation: rec 1.6s ease-in-out infinite; }
  @keyframes rec { 50% { opacity: 0.25; } }
  h1 {
    font-size: clamp(40px, 7.4vw, 92px); font-weight: 700; letter-spacing: -0.045em; line-height: 0.98;
    color: var(--hero-ink); max-width: 15ch; text-shadow: 0 2px 40px rgb(120 20 10 / 0.18);
  }
  .headline { display: block; }
  .mask { display: inline-block; overflow: hidden; vertical-align: top; padding-bottom: 0.08em; margin-bottom: -0.08em; }
  .w { display: inline-block; will-change: transform; }
  .end { display: block; margin-top: 0.18em; font-size: 0.42em; letter-spacing: -0.02em; font-weight: 600; opacity: 0.85; }
  .sub { color: var(--hero-sub); font-size: clamp(16px, 1.6vw, 19px); max-width: 54ch; }
  .cta { display: flex; flex-wrap: wrap; justify-content: center; align-items: center; gap: 22px; margin-top: 6px; }
  .more { display: inline-flex; align-items: center; gap: 6px; color: var(--hero-ink); font-weight: 600; text-decoration: none; font-size: 15px; }
  :global(.more svg) { display: inline-block; transition: transform 0.25s ease; }
  .more:hover :global(svg) { transform: translateY(3px); }

  .stage { position: relative; z-index: 1; perspective: 1600px; padding: 70px 20px 0; max-width: 1040px; margin: 0 auto; }
  .device { transform-origin: 50% 100%; will-change: transform; }
  .glow {
    position: absolute; inset: 30% 6% -10%; border-radius: 50%;
    background: radial-gradient(closest-side, var(--glow), transparent); filter: blur(30px); z-index: -1;
  }

  .proof {
    list-style: none; margin: 44px auto 0; padding: 0; max-width: 980px;
    display: grid; grid-template-columns: repeat(4, 1fr); gap: 0; text-align: left;
  }
  .proof li { display: grid; gap: 6px; padding: 8px 22px; border-left: 1px solid var(--line); }
  .proof li:first-child { border-left: 0; }
  .proof strong { font-size: clamp(28px, 3.4vw, 40px); font-weight: 700; letter-spacing: -0.03em; font-variant-numeric: tabular-nums; }
  .proof span { font-size: 13.5px; line-height: 1.4; color: var(--muted); }
  /* Tablets: four figures side by side get cramped, so two by two from here down. */
  @media (max-width: 860px) {
    .proof { grid-template-columns: 1fr 1fr; row-gap: 16px; margin-top: 32px; max-width: 560px; }
    .proof li:nth-child(3) { border-left: 0; }
    .proof li { padding: 6px 16px; }
  }
  @media (max-width: 1100px) { .hero { padding-top: 136px; } }
  @media (max-width: 760px) {
    .hero { padding-top: 120px; padding-bottom: 0; }
    .proof { margin-top: 28px; max-width: none; }
    .stage { padding-top: 44px; }
    .orb { top: 90px; opacity: 0.5; }
  }
  /* Very wide screens: let the opening breathe. */
  @media (min-width: 1500px) {
    .hero { padding-top: 170px; }
    .stage { max-width: 1160px; }
  }
</style>
