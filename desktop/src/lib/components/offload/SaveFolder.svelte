<script>
  import { fileManager } from "$lib/platform.js";
  import Folder from "@lucide/svelte/icons/folder";
  import Check from "@lucide/svelte/icons/check";
  import ChevronDown from "@lucide/svelte/icons/chevron-down";
  import { toast } from "svelte-sonner";
  import * as Popover from "$lib/components/ui/popover/index.js";
  import { Button, buttonVariants } from "$lib/components/ui/button/index.js";
  import { api } from "$lib/native.js";

  /** Where footage is saved: the folder, Show in Finder / File Explorer / Files, and a switcher of recent folders. */
  let { disabled = false } = $props();
  let places = $state(null);
  let open = $state(false);
  let busy = $state(false);

  api.settings().then((p) => (places = p));

  async function run(fn) {
    busy = true;
    open = false;
    try {
      const next = await fn();
      if (next?.destination) places = next;
    } catch (e) {
      toast.error(e.message);
    } finally {
      busy = false;
    }
  }
</script>

{#if places}
  <div class="tap-row flex flex-wrap items-center gap-3 rounded-xl bg-card p-3 sm:p-4">
    <span class="flex size-9 shrink-0 items-center justify-center rounded-lg bg-background">
      <Folder class="size-[18px]" />
    </span>
    <div class="min-w-20 flex-1">
      <div class="text-[12px] text-muted-foreground">Save to</div>
      <div class="truncate font-mono text-[13px]" title={places.destination}>{places.display}</div>
    </div>
    <Button variant="ghost" size="sm" onclick={() => run(() => api.reveal())} disabled={busy}>Show in {fileManager}</Button>
    <Popover.Root bind:open>
      <Popover.Trigger class={buttonVariants({ variant: "outline", size: "sm" })} disabled={disabled || busy}>
        Change… <ChevronDown class={["transition-transform", open && "rotate-180"]} />
      </Popover.Trigger>
      <Popover.Content align="end" class="w-72 gap-0 rounded-xl p-1">
        <div class="px-3 pb-1 pt-2 text-[11px] font-medium uppercase tracking-wide text-muted-foreground">Recent folders</div>
        {#each places.recent as r (r.path)}
          <button
            class="flex w-full items-center gap-2 rounded-lg px-3 py-2 text-left text-[13px] hover:bg-muted"
            title={r.path}
            onclick={() => run(() => api.setDestination(r.path))}
          >
            <span class="w-4 shrink-0">{#if r.path === places.destination}<Check class="size-4" />{/if}</span>
            <span class="truncate font-mono">{r.display}</span>
          </button>
        {/each}
        {#if places.can_choose || places.destination !== places.default}
          <div class="my-1 border-t"></div>
        {/if}
        <!-- `can_choose` is false on a tablet, where there is no path outside
             the app to pick; the recent list and the default still work. -->
        {#if places.can_choose}
          <button
            class="flex w-full items-center gap-2 rounded-lg px-3 py-2 text-left text-[13px] font-medium hover:bg-muted"
            onclick={() => run(() => api.chooseDestination())}
          >
            <span class="w-4 shrink-0"></span>Choose another folder…
          </button>
        {/if}
        {#if places.destination !== places.default}
          <button
            class="flex w-full items-center gap-2 rounded-lg px-3 py-2 text-left text-[13px] text-muted-foreground hover:bg-muted"
            onclick={() => run(() => api.setDestination(places.default))}
          >
            <span class="w-4 shrink-0"></span>Back to {places.default_display}
          </button>
        {/if}
      </Popover.Content>
    </Popover.Root>
  </div>
{/if}
