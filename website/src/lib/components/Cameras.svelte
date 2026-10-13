<script>
  import SectionHead from "./SectionHead.svelte";
  import { cameras } from "../content.js";
</script>

<section class="section" id="cameras">
  <div class="wrap">
    <SectionHead
      eyebrow="Cameras"
      title="Works with these Osmo models"
      lead="For copying straight from the camera. Receiving from your phone (coming to Offload 2) works with anything that can get files onto it."
    />
    <div class="cams">
      {#each cameras.supported as cam}<span class="cam">{cam}</span>{/each}
      {#each cameras.unsupported as cam}<span class="cam no">{cam} · not supported</span>{/each}
    </div>
    <p class="note">{cameras.note}</p>
  </div>
</section>

<style>
  .cams { display: flex; flex-wrap: wrap; gap: 10px; }
  .cam { background: var(--card); padding: 10px 18px; border-radius: 999px; font: 500 15px var(--font); }
  .no { color: var(--muted); }
  .note { color: var(--muted); font-size: 14px; margin-top: 18px; max-width: 75ch; }
</style>
