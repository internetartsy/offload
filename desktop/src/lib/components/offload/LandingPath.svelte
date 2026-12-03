<script>
  /**
   * "Where the next clip lands": the save folder, the folders the layout
   * adds, then the file, as one line. Used by Settings and the save dialog,
   * fed by `landing()` in `$lib/filing.js`.
   */
  let { parts = [], class: className = "" } = $props();
</script>

<div class={["rounded-xl bg-black/[0.04] px-3 py-2.5 dark:bg-white/[0.05]", className]}>
  <div class="text-label font-medium uppercase tracking-wide text-muted-foreground">Where the next clip lands</div>
  <div class="mt-1.5 flex flex-wrap items-center gap-x-1 gap-y-1 font-mono text-[12px]">
    {#each parts as part, i (i)}
      {#if i > 0}<span class="text-muted-foreground" aria-hidden="true">/</span>{/if}
      <span class={i === parts.length - 1 ? "text-muted-foreground" : "font-medium"}>{part}</span>
    {/each}
  </div>
</div>
