<script>
  import SectionHead from "./SectionHead.svelte";
  import FeatureArt from "./FeatureArt.svelte";
  import { features } from "../content.js";
  import { reveal } from "../motion.js";
</script>

<section class="section" id="features">
  <div class="wrap">
    <SectionHead eyebrow="The details" title="The small things that save an evening" center />
    <div class="grid" use:reveal={{ y: 50, stagger: 0.1 }}>
      {#each features as f, i}
        <article class="card" class:wide={i === 0 || i === 3} data-stagger>
          <div class="art"><FeatureArt kind={f.art} /></div>
          <h3>{f.title}</h3>
          <p>{f.text}</p>
        </article>
      {/each}
    </div>
  </div>
</section>

<style>
  .grid { display: grid; grid-template-columns: repeat(3, 1fr); gap: 16px; }
  .card {
    background: var(--card); box-shadow: var(--card-shadow); border-radius: 28px; padding: 26px; display: grid; gap: 8px; align-content: start; min-width: 0;
    transition: transform 0.4s cubic-bezier(0.2, 0.7, 0.2, 1), box-shadow 0.4s;
  }
  .card:hover { transform: translateY(-4px); box-shadow: 0 24px 50px -28px rgb(0 0 0 / 0.35); }
  .wide { grid-column: span 2; grid-template-columns: 1fr 1fr; align-items: center; column-gap: 28px; }
  .wide .art { grid-row: span 2; margin-bottom: 0; }
  .art { background: var(--chip); border-radius: 18px; padding: 16px 20px; margin-bottom: 10px; }
  h3 { font-size: 20px; font-weight: 600; letter-spacing: -0.02em; }
  p { color: var(--muted); font-size: 15px; }
  @media (max-width: 900px) {
    .grid { grid-template-columns: 1fr 1fr; }
    .wide { grid-column: span 2; }
  }
  @media (max-width: 560px) {
    .grid { grid-template-columns: 1fr; }
    .wide { grid-column: auto; grid-template-columns: 1fr; }
    .wide .art { grid-row: auto; margin-bottom: 10px; }
  }
</style>
