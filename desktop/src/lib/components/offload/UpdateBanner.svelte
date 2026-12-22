<script>
  import Download from "@lucide/svelte/icons/download";
  import X from "@lucide/svelte/icons/x";
  import { toast } from "svelte-sonner";
  import { Button } from "$lib/components/ui/button/index.js";
  import { Progress } from "$lib/components/ui/progress/index.js";
  import { installAndRestart } from "$lib/updates.js";
  import { releaseNotes } from "$lib/notes.js";

  /**
   * "Offload X is available": update in place and restart. Waits while a
   * copy is running, so a transfer is never cut off by an update.
   */
  let { update, busy = false, onLater } = $props();

  // Sanitised by releaseNotes: no links, pictures, scripts or attributes.
  const notes = $derived(releaseNotes(update?.body));

  let installing = $state(false);
  let fraction = $state(0);

  async function install() {
    installing = true;
    try {
      await installAndRestart(update, (f) => (fraction = f ?? fraction));
    } catch (e) {
      installing = false;
      toast.error(`The update didn't install: ${e?.message || e}. Offload keeps working as it is.`);
    }
  }
</script>

<div class="relative z-10 mx-auto w-full max-w-3xl px-5 pt-4" role="status">
  <div class="flex flex-wrap items-center gap-3 rounded-2xl border bg-card px-4 py-3 shadow-sm">
    <Download class="size-4 shrink-0 text-rec" />
    <div class="min-w-0 flex-1 text-[13px]">
      <span class="font-medium">A new version of Offload is available.</span>
      <span class="text-muted-foreground">
        {busy ? "It can install when the current copy finishes." : "Updating keeps your save folder, camera pairing and plan."}
      </span>
      {#if notes}
        <details class="mt-1.5">
          <summary class="cursor-pointer text-[12.5px] text-muted-foreground hover:text-foreground">What's new</summary>
          <!-- eslint-disable-next-line svelte/no-at-html-tags -- sanitised by releaseNotes -->
          <div class="release-notes mt-1.5 max-h-48 overflow-auto text-[12.5px] leading-5">{@html notes}</div>
        </details>
      {/if}
      {#if installing}<Progress value={fraction * 100} class="mt-2 h-1" />{/if}
    </div>
    {#if !installing}
      <Button size="sm" disabled={busy} onclick={install}>Update now</Button>
      <Button variant="ghost" size="icon" aria-label="Later" title="Remind me later" onclick={onLater}><X /></Button>
    {:else}
      <span class="text-[12px] tabular-nums text-muted-foreground">{fraction >= 1 ? "Restarting…" : `${Math.round(fraction * 100)}%`}</span>
    {/if}
  </div>
</div>

<style>
  .release-notes :global(ul) { list-style: disc; padding-left: 1.1rem; }
  .release-notes :global(ol) { list-style: decimal; padding-left: 1.1rem; }
  .release-notes :global(h1),
  .release-notes :global(h2),
  .release-notes :global(h3),
  .release-notes :global(h4) { font-weight: 600; margin-top: 0.4rem; }
  .release-notes :global(p + p) { margin-top: 0.35rem; }
  .release-notes :global(code) { font-family: var(--font-mono, monospace); font-size: 0.92em; }
</style>
