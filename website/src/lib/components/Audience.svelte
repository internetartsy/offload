<script>
  import SectionHead from "./SectionHead.svelte";
  import { audience } from "../content.js";
</script>

<section class="section" id="for">
  <div class="wrap">
    <SectionHead eyebrow={audience.eyebrow} title={audience.title} lead={audience.lead} />
    <div class="grid">
      {#each audience.people as p}
        <article class="card">
          <h3>{p.who}</h3>
          <p>{p.why}</p>
        </article>
      {/each}
    </div>
  </div>
</section>

<style>
  .grid { display: grid; grid-template-columns: repeat(3, 1fr); gap: 16px; }
  .card { background: var(--card); box-shadow: var(--card-shadow); border-radius: var(--radius); padding: 22px; display: grid; gap: 8px; align-content: start; min-width: 0; }
  h3 { font-size: 18px; font-weight: 600; }
  p { color: var(--muted); font-size: 14.5px; }
  @media (max-width: 760px) { .grid { grid-template-columns: 1fr; } }
</style>
