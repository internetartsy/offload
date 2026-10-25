<script>
  import SectionHead from "./SectionHead.svelte";
  import { audience } from "../content.js";
  import { reveal } from "../motion.js";
</script>

<section class="section" id="for">
  <div class="wrap">
    <SectionHead eyebrow={audience.eyebrow} title={audience.title} lead={audience.lead} />
    <div class="grid" use:reveal={{ stagger: 0.1 }}>
      {#each audience.people as p}
        <article class="card" data-stagger>
          <h3>{p.who}</h3>
          <p>{p.why}</p>
        </article>
      {/each}
    </div>
  </div>
</section>

<style>
  .grid { display: grid; grid-template-columns: repeat(3, 1fr); gap: 16px; }
  .card {
    background: var(--card); box-shadow: var(--card-shadow); border-radius: var(--radius); padding: 22px; display: grid; gap: 8px; align-content: start; min-width: 0;
    transition: transform 0.4s cubic-bezier(0.2, 0.7, 0.2, 1), box-shadow 0.4s;
  }
  .card:hover { transform: translateY(-3px); box-shadow: 0 20px 44px -20px rgb(0 0 0 / 0.2); }
  h3 { font-size: 18px; font-weight: 600; }
  p { color: var(--muted); font-size: 14.5px; }
  /* Three text columns get too narrow to read before the phone breakpoint. */
  @media (max-width: 900px) { .grid { grid-template-columns: 1fr; max-width: 560px; margin-inline: auto; } }
</style>
