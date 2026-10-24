<script>
  import { toast } from "svelte-sonner";
  import { api, inTauri, OUTSIDE_APP } from "$lib/native.js";
  import { RadioGroup, RadioGroupItem } from "$lib/components/ui/radio-group/index.js";
  import SaveFolder from "./SaveFolder.svelte";

  /** Settings tab: where copies go and how they are filed. `busy` locks both while a copy runs. */
  let { busy = false } = $props();

  const SORTING = [
    { id: "by_quality", label: "By quality", help: "4K 60fps Landscape, 1080p 30fps Portrait, Photos …" },
    { id: "by_date", label: "By day", help: "One folder per shoot day, like 2026-10-14." },
    { id: "by_date_and_quality", label: "By day, then quality", help: "2026-10-14 / 4K 60fps Landscape." },
    { id: "flat", label: "All together", help: "Every clip straight into the save folder." },
  ];

  let settings = $state(null);
  const mode = $derived(settings?.sort_mode ?? (settings?.sort_by_quality === false ? "flat" : "by_quality"));

  async function load() {
    if (!inTauri) return;
    try {
      settings = await api.settings();
    } catch (e) {
      toast.error(e.message);
    }
  }
  load();

  async function choose(next) {
    if (!settings || next === mode) return;
    const before = settings;
    settings = { ...settings, sort_mode: next }; // move the choice at once
    try {
      settings = await api.setSortMode(next);
    } catch (e) {
      settings = before;
      toast.error(e.message);
    }
  }
</script>

<div class="grid gap-4" id="panel-settings" role="tabpanel" aria-labelledby="tab-settings">
  {#if !inTauri}
    <div class="rounded-xl border border-amber-200 bg-amber-50 p-4 text-center text-[13px] text-amber-900" role="alert">{OUTSIDE_APP}</div>
  {/if}

  <section class="rounded-2xl border bg-card/90 p-5 shadow-sm backdrop-blur">
    <h2 class="text-[15px] font-semibold tracking-tight">Save folder</h2>
    <p class="mt-1 text-[13px] text-muted-foreground">Copies land here. A clip with a name already in the folder is never overwritten; the new one gets -1, -2 …</p>
    <div class="mt-4">
      <SaveFolder disabled={busy} />
    </div>
  </section>

  <section class="rounded-2xl border bg-card/90 p-5 shadow-sm backdrop-blur">
    <h2 class="text-[15px] font-semibold tracking-tight" id="sort-label">How clips are filed</h2>
    <p class="mt-1 text-[13px] text-muted-foreground">Applies to the next copy; clips already saved stay where they are.</p>
    <RadioGroup class="mt-4 grid gap-1" value={mode} onValueChange={choose} disabled={!settings || busy} aria-labelledby="sort-label">
      {#each SORTING as s (s.id)}
        <label class="flex cursor-pointer items-start gap-3 rounded-xl px-3 py-2.5 hover:bg-black/[0.04] dark:hover:bg-white/[0.06]">
          <RadioGroupItem value={s.id} class="mt-0.5" />
          <span class="min-w-0">
            <span class="block text-[14px] font-medium">{s.label}</span>
            <span class="block text-[12.5px] text-muted-foreground">{s.help}</span>
          </span>
        </label>
      {/each}
    </RadioGroup>
  </section>

  {#if busy}
    <p class="text-center text-[12.5px] text-muted-foreground" role="status">A copy is running. Folder and filing can change once it finishes.</p>
  {/if}
</div>
