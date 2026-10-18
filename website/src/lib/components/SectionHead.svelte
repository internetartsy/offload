<script>
  import { reveal } from "../motion.js";
  let { eyebrow = "", title, lead = "", center = false } = $props();
</script>

<header class:center use:reveal={{ y: 28 }}>
  {#if eyebrow}<span class="eyebrow" data-stagger>{eyebrow}</span>{/if}
  <h2 class="h2" data-stagger>{title}</h2>
  {#if lead}<p class="lead" data-stagger>{lead}</p>{/if}
</header>

<style>
  header { display: grid; gap: 14px; margin-bottom: 44px; }
  .center { justify-items: center; text-align: center; }
  .center .lead { margin-inline: auto; }
</style>
