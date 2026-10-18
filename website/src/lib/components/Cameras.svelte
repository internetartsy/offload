<script>
  import SectionHead from "./SectionHead.svelte";
  import { cameras } from "../content.js";
  import { onMount } from "svelte";
  import { gsap, ScrollTrigger, reveal, reduced } from "../motion.js";

  const all = cameras.groups.flatMap((g) => g.models.filter((m) => m !== "Any action camera"));

  const brands = ["DJI", "GoPro", "Insta360", "Hover Air", "Akaso", "SJCAM", "Sony"];

  let section;

  onMount(() => {
    if (reduced()) return;
    const ctx = gsap.context(() => {
      gsap.utils.toArray(".brand-chip").forEach((chip, i) => {
        gsap.from(chip, {
          scale: 0.85, autoAlpha: 0,
          duration: 0.6, delay: i * 0.06,
          ease: "back.out(1.7)",
          scrollTrigger: { trigger: chip, start: "top 92%", once: true },
        });
      });
    }, section);
    return () => ctx.revert();
  });
</script>

<section class="section" id="cameras" bind:this={section}>
  <div class="brand-bar" aria-label="Supported camera brands">
    <div class="brand-track">
      {#each brands as b}<span class="brand-chip">{b}</span>{/each}
    </div>
  </div>

  <div class="marquee" aria-hidden="true">
    <div class="belt">
      {#each [0, 1] as _}{#each all as m}<span>{m}</span>{/each}{/each}
    </div>
  </div>

  <div class="wrap">
    <SectionHead
      eyebrow="Cameras"
      title="Works with your action camera"
      lead="DJI Osmo cameras connect straight to Offload. GoPro is on the way, and every other camera comes in through your phone."
    />
    <div class="groups" use:reveal={{ stagger: 0.12 }}>
      {#each cameras.groups as group}
        <article class="group" data-stagger>
          <div class="top">
            <h3>{group.title}</h3>
            <span class="tag {group.tone}">{group.tag}</span>
          </div>
          <p class="how">{group.how}</p>
          <div class="cams">
            {#each group.models as cam}<span class="cam">{cam}</span>{/each}
          </div>
        </article>
      {/each}
    </div>
    <p class="note">{cameras.note}</p>
  </div>
</section>

<style>
  .brand-bar { display: flex; justify-content: center; margin-bottom: 28px; }
  .brand-track { display: flex; gap: 12px; flex-wrap: wrap; justify-content: center; padding-inline: 20px; }
  .brand-chip {
    font: 700 clamp(16px, 2vw, 22px) var(--font); letter-spacing: -0.02em;
    color: var(--text); padding: 10px 24px; border-radius: 999px;
    background: var(--card); box-shadow: var(--card-shadow);
    white-space: nowrap; will-change: transform;
    transition: transform 0.3s cubic-bezier(0.2, 0.7, 0.2, 1), box-shadow 0.3s;
  }
  .brand-chip:hover {
    transform: translateY(-2px) scale(1.04);
    box-shadow: 0 8px 24px -8px rgb(0 0 0 / 0.18);
  }

  .marquee { overflow: hidden; margin-bottom: 40px; mask-image: linear-gradient(90deg, transparent 2%, #000 14%, #000 86%, transparent 98%); }
  .belt { display: flex; gap: 48px; padding-right: 48px; width: max-content; animation: belt 60s linear infinite; }
  .belt span { font-size: clamp(15px, 1.8vw, 18px); font-weight: 500; letter-spacing: -0.01em; color: var(--faint); white-space: nowrap; opacity: 0.5; transition: opacity 0.3s; }
  .belt span:hover { opacity: 1; }
  @keyframes belt { to { transform: translateX(-50%); } }

  .groups { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 16px; }
  .group { background: var(--card); box-shadow: var(--card-shadow); border-radius: var(--radius); padding: 24px; display: grid; gap: 12px; align-content: start; transition: transform 0.35s cubic-bezier(0.2, 0.7, 0.2, 1), box-shadow 0.35s; }
  .group:hover { transform: translateY(-3px); box-shadow: 0 20px 44px -20px rgb(0 0 0 / 0.22); }
  .top { display: flex; justify-content: space-between; align-items: center; gap: 10px; }
  h3 { font-size: 20px; font-weight: 600; }
  .tag { font: 600 12px var(--font); padding: 4px 10px; border-radius: 999px; white-space: nowrap; }
  .yes { background: var(--ink); color: var(--bg); }
  .soon { background: var(--sky-3); color: var(--rec); }
  .phone { background: var(--bg); color: var(--text); border: 1px solid var(--line); }
  .how { color: var(--muted); font-size: 14px; }
  .cams { display: flex; flex-wrap: wrap; gap: 8px; }
  .cam { background: var(--chip); padding: 7px 14px; border-radius: 999px; font: 500 14px var(--font); }
  .note { color: var(--muted); font-size: 14px; margin-top: 18px; max-width: 75ch; }
  @media (max-width: 900px) { .groups { grid-template-columns: minmax(0, 1fr); } }
  @media (max-width: 640px) { .brand-track { gap: 8px; } .brand-chip { padding: 8px 16px; } }
</style>
