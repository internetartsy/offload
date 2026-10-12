<script>
  let { eyebrow = "", title, lead = "", center = false } = $props();
</script>

<header class:center>
  {#if eyebrow}<span class="eyebrow">{eyebrow}</span>{/if}
  <h2 class="h2">{title}</h2>
  {#if lead}<p class="lead">{lead}</p>{/if}
</header>

<style>
  header { display: grid; gap: 14px; margin-bottom: 44px; }
  .center { justify-items: center; text-align: center; }
  .center .lead { margin-inline: auto; }
</style>
