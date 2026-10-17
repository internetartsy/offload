<script>
  import Download from "@lucide/svelte/icons/download";
  import X from "@lucide/svelte/icons/x";
  import { toast } from "svelte-sonner";
  import { Button } from "$lib/components/ui/button/index.js";
  import { Progress } from "$lib/components/ui/progress/index.js";
  import { installAndRestart } from "$lib/updates.js";

  /**
   * "Offload X is available": update in place and restart. Waits while a
   * copy is running, so a transfer is never cut off by an update.
   */
  let { update, busy = false, onLater } = $props();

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
      <span class="font-medium">Offload {update.version} is available.</span>
      <span class="text-muted-foreground">
        {busy ? "It can install when the current copy finishes." : "Updating keeps your save folder, camera pairing and plan."}
      </span>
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
