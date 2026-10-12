<script>
  import SectionHead from "./SectionHead.svelte";
  import FeatureArt from "./FeatureArt.svelte";
  import { features } from "../content.js";
</script>

<section class="section" id="features">
  <div class="wrap">
    <SectionHead eyebrow="The details" title="The small things that save an evening" />
    <div class="grid">
      {#each features as f}
        <article class="card">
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
  .card { background: var(--card); border-radius: var(--radius); padding: 22px; display: grid; gap: 8px; align-content: start; min-width: 0; }
  .art { background: var(--card-2); border-radius: 16px; padding: 14px 18px; margin-bottom: 8px; }
  h3 { font-size: 18px; font-weight: 600; }
  p { color: var(--muted); font-size: 14.5px; }
  @media (max-width: 900px) { .grid { grid-template-columns: 1fr 1fr; } }
  @media (max-width: 560px) { .grid { grid-template-columns: 1fr; } }
</style>
