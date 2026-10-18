<script>
  import SectionHead from "./SectionHead.svelte";
  import { ways } from "../content.js";
  import { reveal } from "../motion.js";
</script>

<section class="section" id="ways">
  <div class="wrap">
    <SectionHead
      eyebrow="One app, two ways in"
      title="Straight from the camera, or through your phone"
      lead="Use whichever matches where your clips are right now. The camera route is built into Offload; the phone route runs as a separate receiver until it moves into the app."
    />
    <div class="grid" use:reveal={{ stagger: 0.14 }}>
      {#each ways as way}
        <article class="card" data-stagger>
          <div class="route">
            {#each way.route as stop, i}
              <span class="stop">{stop}</span>{#if i < way.route.length - 1}<span class="arrow" aria-hidden="true">→</span>{/if}
            {/each}
          </div>
          <h3>{way.name}</h3>
          <ul>
            {#each way.points as point}<li>{point}</li>{/each}
          </ul>
          <p class="when"><strong>Use it when</strong> {way.when.charAt(0).toLowerCase() + way.when.slice(1)}</p>
        </article>
      {/each}
    </div>
  </div>
</section>

<style>
  .grid { display: grid; grid-template-columns: 1fr 1fr; gap: 20px; }
  .card {
    background: var(--card); box-shadow: var(--card-shadow); border-radius: var(--radius); padding: 30px; display: grid; gap: 16px; align-content: start; min-width: 0;
    transition: transform 0.4s cubic-bezier(0.2, 0.7, 0.2, 1), box-shadow 0.4s;
  }
  .card:hover { transform: translateY(-3px); box-shadow: 0 20px 44px -20px rgb(0 0 0 / 0.2); }
  .route { display: flex; flex-wrap: wrap; align-items: center; gap: 8px; }
  .stop { background: var(--chip); border-radius: 999px; padding: 5px 12px; font: 500 13px var(--font); }
  .arrow { color: var(--faint); }
  h3 { font-size: 24px; font-weight: 600; }
  ul { margin: 0; padding-left: 18px; display: grid; gap: 8px; color: var(--muted); }
  .when { font-size: 14.5px; padding-top: 16px; border-top: 1px solid var(--line); }
  @media (max-width: 820px) { .grid { grid-template-columns: 1fr; } }
</style>
