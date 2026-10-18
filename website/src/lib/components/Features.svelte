<script>
  import { onMount } from "svelte";
  import SectionHead from "./SectionHead.svelte";
  import FeatureArt from "./FeatureArt.svelte";
  import { features } from "../content.js";
  import { gsap, reveal, reduced } from "../motion.js";

  let grid;

  const artAnimations = {
    folders: { rotation: -6, scale: 0.7, y: 20 },
    sort: { x: 40, scale: 0.85, rotation: 3 },
    check: { scale: 0.6, rotation: 0, y: -15 },
    resume: { x: -30, scale: 0.8, rotation: -3 },
    disk: { scale: 0.5, rotation: 8 },
    reveal: { y: 30, scale: 0.75, rotation: -5 },
  };

  onMount(() => {
    if (reduced()) return;
    const ctx = gsap.context(() => {
      document.querySelectorAll(".card").forEach((card) => {
        const svg = card.querySelector(".art svg");
        if (!svg) return;
        const kind = card.dataset.art;
        const anim = artAnimations[kind] || {};
        gsap.from(svg, {
          ...anim, autoAlpha: 0,
          duration: 1, ease: "back.out(1.6)",
          scrollTrigger: { trigger: card, start: "top 88%", once: true },
        });
      });
    }, grid);
    return () => ctx.revert();
  });
</script>

<section class="section" id="features">
  <div class="wrap">
    <SectionHead eyebrow="The details" title="The small things that save an evening" center />
    <div class="grid" bind:this={grid} use:reveal={{ y: 50, stagger: 0.1 }}>
      {#each features as f, i}
        <article class="card" class:wide={i === 0 || i === 3} data-stagger data-art={f.art}>
          <div class="art"><FeatureArt kind={f.art} /></div>
          <h3>{f.title}</h3>
          <p>{f.text}</p>
        </article>
      {/each}
    </div>
  </div>
</section>

<style>
  .grid { display: grid; grid-template-columns: repeat(3, 1fr); gap: 14px; }
  .card {
    background: var(--card); box-shadow: var(--card-shadow); border-radius: 24px; padding: 22px; display: grid; gap: 6px; align-content: start; min-width: 0;
    transition: transform 0.45s cubic-bezier(0.2, 0.7, 0.2, 1), box-shadow 0.45s;
  }
  .card:hover { transform: translateY(-5px); box-shadow: 0 28px 56px -28px rgb(0 0 0 / 0.3); }
  .card:hover .art { background: color-mix(in srgb, var(--rec) 8%, var(--chip)); }
  .wide { grid-column: span 2; grid-template-columns: auto 1fr; grid-template-rows: auto 1fr; align-items: start; column-gap: 22px; padding: 28px 30px; }
  .wide .art { grid-column: 1; grid-row: 1 / 3; margin-bottom: 0; align-self: center; display: grid; place-items: center; width: 200px; }
  .wide h3 { grid-column: 2; grid-row: 1; align-self: end; }
  .wide p { grid-column: 2; grid-row: 2; align-self: start; }
  .art {
    background: var(--chip); border-radius: 16px; padding: 14px 18px; margin-bottom: 8px;
    transition: background 0.45s;
  }
  .card:not(.wide) .art { max-height: 120px; overflow: hidden; display: grid; place-items: center; }
  h3 { font-size: 18px; font-weight: 600; letter-spacing: -0.02em; }
  p { color: var(--muted); font-size: 14.5px; }
  @media (max-width: 900px) {
    .grid { grid-template-columns: 1fr 1fr; }
    .wide { grid-column: span 2; }
  }
  @media (max-width: 560px) {
    .grid { grid-template-columns: 1fr; }
    .wide { grid-column: auto; grid-template-columns: 1fr; grid-template-rows: auto; align-content: start; padding: 22px; }
    .wide .art { grid-column: auto; grid-row: auto; margin-bottom: 8px; align-self: auto; width: auto; min-height: auto; max-height: 120px; overflow: hidden; }
    .wide h3, .wide p { grid-column: auto; grid-row: auto; }
  }
</style>
