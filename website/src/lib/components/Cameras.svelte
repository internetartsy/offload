<script>
  import SectionHead from "./SectionHead.svelte";
  import { cameras } from "../content.js";
</script>

<section class="section" id="cameras">
  <div class="wrap">
    <SectionHead
      eyebrow="Cameras"
      title="Works with your action camera"
      lead="DJI Osmo cameras connect straight to Offload. GoPro is on the way, and every other camera comes in through your phone."
    />
    <div class="groups">
      {#each cameras.groups as group}
        <article class="group">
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
  .groups { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 16px; }
  .group { background: var(--card); border-radius: var(--radius); padding: 24px; display: grid; gap: 12px; align-content: start; }
  .top { display: flex; justify-content: space-between; align-items: center; gap: 10px; }
  h3 { font-size: 20px; font-weight: 600; }
  .tag { font: 600 12px var(--font); padding: 4px 10px; border-radius: 999px; white-space: nowrap; }
  .yes { background: var(--ink); color: var(--bg); }
  .soon { background: var(--sky-3); color: var(--rec); }
  .phone { background: var(--bg); color: var(--text); border: 1px solid var(--line); }
  .how { color: var(--muted); font-size: 14px; }
  .cams { display: flex; flex-wrap: wrap; gap: 8px; }
  .cam { background: var(--bg); padding: 7px 14px; border-radius: 999px; font: 500 14px var(--font); }
  .note { color: var(--muted); font-size: 14px; margin-top: 18px; max-width: 75ch; }
  @media (max-width: 900px) { .groups { grid-template-columns: minmax(0, 1fr); } }
</style>
