<script>
  /**
   * The head of a Settings card: an icon tile, the title and what it is for,
   * with an optional control (a switch, a total) on the right. One look for
   * every card, so the page reads as one list. Cards sit under a group's
   * `<h2>` in Settings, so the title is an `<h3>`.
   */
  let { icon, title, id = undefined, helpId = undefined, children = undefined, aside = undefined } = $props();
  const Icon = $derived(icon);
</script>

<div class="flex items-start gap-3">
  <span class="grid size-9 shrink-0 place-items-center rounded-xl bg-background text-rec" aria-hidden="true">
    <Icon class="size-[18px]" />
  </span>
  <div class="min-w-0 flex-1">
    <h3 class="text-title font-semibold tracking-tight" {id}>{title}</h3>
    {#if children}
      <div class="mt-0.5 text-help text-muted-foreground" id={helpId}>{@render children()}</div>
    {/if}
  </div>
  {#if aside}
    <div class="shrink-0 pt-1">{@render aside()}</div>
  {/if}
</div>
