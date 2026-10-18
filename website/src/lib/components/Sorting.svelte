<script>
  /**
   * "Already sorted": as you scroll, loose clips drop into folders named for
   * how they were shot. Scrubbed, so the clips move with your finger.
   */
  import { onMount } from "svelte";
  import { gsap, reduced } from "../motion.js";

  const folders = ["4K 60fps Landscape", "1080p 30fps Portrait", "4K 120fps Slow motion"];
  const clips = [
    { name: "0122_D.MP4", to: 0 }, { name: "0093_D.MP4", to: 1 }, { name: "0085_D.MP4", to: 2 },
    { name: "0087_D.MP4", to: 0 }, { name: "0081_D.MP4", to: 1 }, { name: "0079_D.MP4", to: 0 },
  ];

  let root;

  onMount(() => {
    if (reduced()) return;
    const ctx = gsap.context(() => {
      const chips = gsap.utils.toArray(".chip");
      const slots = gsap.utils.toArray(".slot");
      const tl = gsap.timeline({
        scrollTrigger: { trigger: ".board", start: "top 75%", end: "bottom 45%", scrub: 0.8, invalidateOnRefresh: true },
      });
      chips.forEach((chip, i) => {
        const slot = slots.find((s) => s.dataset.name === chip.dataset.name);
        // Measured from the chip's resting place, so it's right after a resize too.
        const gap = () => {
          const a = chip.getBoundingClientRect(), b = slot.getBoundingClientRect();
          const cur = gsap.getProperty(chip, "x"), curY = gsap.getProperty(chip, "y");
          return { x: b.left - (a.left - cur), y: b.top - (a.top - curY) };
        };
        tl.fromTo(chip,
          { x: 0, y: 0, rotate: (i % 2 ? 1 : -1) * (4 + i), opacity: 1 },
          { x: () => gap().x, y: () => gap().y, rotate: 0, ease: "power2.inOut", duration: 1 }, i * 0.35);
        tl.to(chip, { opacity: 0, duration: 0.15 }, i * 0.35 + 0.95);
        tl.fromTo(slot, { opacity: 0, y: -6 }, { opacity: 1, y: 0, duration: 0.2 }, i * 0.35 + 0.9);
      });
    }, root);
    return () => ctx.revert();
  });
</script>

<section class="section sorting" id="files" bind:this={root}>
  <div class="wrap">
    <header>
      <span class="eyebrow">Where footage goes</span>
      <h2 class="h2">Already sorted<br />when you open the folder.</h2>
      <p class="lead">Every clip lands in a folder named for how it was shot: resolution, frame rate, orientation. Slow motion gets its own.</p>
    </header>

    <div class="board">
      <div class="pile" aria-hidden="true">
        {#each clips as c}<span class="chip" data-name={c.name}>{c.name}</span>{/each}
      </div>
      <div class="folders">
        {#each folders as f, fi}
          <div class="folder">
            <div class="fname"><svg viewBox="0 0 24 20" aria-hidden="true"><path d="M2 4a2 2 0 0 1 2-2h5l2 2h9a2 2 0 0 1 2 2v10a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2z" /></svg>{f}</div>
            <div class="slots">
              {#each clips as c}
                {#if c.to === fi}<span class="slot" data-name={c.name}>DJI_…{c.name}</span>{/if}
              {/each}
            </div>
          </div>
        {/each}
      </div>
    </div>
  </div>
</section>

<style>
  header { display: grid; gap: 14px; text-align: center; justify-items: center; margin-bottom: 28px; }
  .board { display: grid; gap: 40px; }
  .pile { display: flex; flex-wrap: wrap; justify-content: center; gap: 10px; min-height: 44px; }
  .chip {
    font: 500 12.5px var(--mono); padding: 10px 14px; border-radius: 12px; background: var(--ink); color: var(--bg);
    box-shadow: 0 10px 24px -10px rgb(0 0 0 / 0.4); will-change: transform; position: relative; z-index: 2;
  }
  .folders { display: grid; grid-template-columns: repeat(3, 1fr); gap: 16px; }
  .folder { background: var(--card); box-shadow: var(--card-shadow); border-radius: var(--radius); padding: 18px; min-height: 180px; display: grid; align-content: start; gap: 14px; }
  .fname { display: flex; align-items: center; gap: 10px; font-weight: 600; font-size: 15px; }
  .fname svg { width: 22px; flex: none; fill: var(--rec); }
  .slots { display: grid; gap: 8px; }
  .slot { font: 12px var(--mono); padding: 9px 12px; border-radius: 10px; background: var(--chip); color: var(--muted); }
  @media (max-width: 760px) {
    .folders { grid-template-columns: 1fr; }
    .folder { min-height: 0; }
  }
</style>
