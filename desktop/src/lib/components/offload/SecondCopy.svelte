<script>
  import HardDrive from "@lucide/svelte/icons/hard-drive";
  import { toast } from "svelte-sonner";
  import { Button } from "$lib/components/ui/button/index.js";
  import { api } from "$lib/native.js";
  import FindDrives from "./FindDrives.svelte";

  /**
   * The optional second copy: each clip is also copied, from this computer,
   * to another drive such as a shuttle SSD or a NAS. Read from and saved to
   * the engine's settings.
   */
  let { disabled = false } = $props();
  let places = $state(null);
  let busy = $state(false);

  api.settings().then((p) => (places = p)).catch(() => {});

  async function run(fn, done) {
    busy = true;
    try {
      const next = await fn();
      if (next && !next.cancelled) {
        places = next;
        toast.success(done);
      }
    } catch (e) {
      toast.error(e.message);
    } finally {
      busy = false;
    }
  }

  const choose = () => run(() => api.chooseSecondaryDestination(), "Clips will also be copied there");
  const clear = () => run(() => api.setSecondaryDestination(null), "Second copy turned off");
  const useDrive = (d) => run(() => api.setSecondaryDestination(d.mount_point), `Clips will also be copied to ${d.name || d.mount_point}`);
</script>

{#if places?.secondary_destination}
  <div class="tap-row flex items-center gap-3 rounded-xl bg-card p-3 sm:p-4">
    <span
      class={[
        "flex size-9 shrink-0 items-center justify-center rounded-lg",
        places.secondary_connected ? "bg-emerald-500/10 text-emerald-600 dark:text-emerald-400" : "bg-amber-500/15 text-amber-700 dark:text-amber-300",
      ]}
    >
      <HardDrive class="size-[18px]" />
    </span>
    <div class="min-w-0 flex-1">
      <div class="truncate font-mono text-[13px]" title={places.secondary_destination}>{places.secondary_display || places.secondary_destination}</div>
      <div class="text-[12px] text-muted-foreground">
        {places.secondary_connected ? "Each clip is copied here too, in the same folders." : "Not connected. Plug it in before you copy, or clips go to the save folder only."}
      </div>
    </div>
  </div>
  <div class="mt-3 flex flex-wrap gap-2">
    <Button size="sm" variant="outline" onclick={choose} disabled={disabled || busy}>Change drive…</Button>
    <Button size="sm" variant="ghost" onclick={clear} disabled={disabled || busy}>Turn off</Button>
  </div>
{:else if places}
  <div class="flex items-center justify-between gap-3">
    <span class="text-[13px] text-muted-foreground">Off</span>
    <Button size="sm" variant="outline" onclick={choose} disabled={disabled || busy}><HardDrive />Choose drive…</Button>
  </div>
{/if}

{#if places}
  <div class="mt-4"><FindDrives onDrive={useDrive} disabled={disabled || busy} /></div>
{/if}
