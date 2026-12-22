<script>
  /** Bluetooth signal, 1–4 bars (see format.signal). */
  let { level = 4 } = $props();
</script>

<span class="inline-flex items-end gap-[2px]" role="img" aria-label="Signal {level} of 4">
  {#each [1, 2, 3, 4] as n (n)}
    <span
      class={["w-[3px] rounded-sm", n <= level ? "bg-foreground/80" : "bg-foreground/15"]}
      style="height: {3 + n * 2.5}px"
    ></span>
  {/each}
</span>
