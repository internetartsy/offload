<script>
  import { animateList } from "$lib/animate.js";
  import { api, followFolderChanges, inTauri } from "$lib/native.js";
  import { bytes } from "$lib/format.js";
  import { fileManager } from "$lib/platform.js";
  import { toast } from "svelte-sonner";
  import { Button } from "$lib/components/ui/button/index.js";
  import ChevronRight from "@lucide/svelte/icons/chevron-right";
  import Folder from "@lucide/svelte/icons/folder";
  import Unplug from "@lucide/svelte/icons/unplug";
  import History from "@lucide/svelte/icons/history";
  import SectionHead from "./SectionHead.svelte";

  /** How much Offload has copied, from which camera, read from the record in each save folder. */
  let history = $state(null);
  let error = $state(null);

  async function load() {
    error = null;
    try {
      history = await api.copyHistory();
    } catch (e) {
      error = e?.message ?? String(e);
    }
  }
  if (inTauri) load();
  // Footage moved or deleted outside Offload (or a save folder's drive
  // unplugged): read the record again. Totals still count what was copied.
  $effect(() => {
    const stop = followFolderChanges(load);
    return () => stop.then((f) => f());
  });

  const largest = $derived(Math.max(1, ...(history?.cameras ?? []).map((c) => c.bytes)));
  const clips = (n) => `${n} ${n === 1 ? "clip" : "clips"}`;
  // Oldest month first, so the bars read left to right like a timeline.
  const byMonth = (cam) => [...cam.months].sort((a, b) => a.month.localeCompare(b.month));
  const monthLabel = (m) => new Date(`${m}-01T12:00:00`).toLocaleString(undefined, { month: "short", year: "numeric" });
</script>

<section class="rounded-2xl border bg-card p-5 shadow-sm" aria-labelledby="history-title">
  <SectionHead icon={History} title="Copied by Offload" id="history-title">
    Per camera, from the record Offload keeps in each save folder. It counts what was copied, even if you have moved or
    deleted it since, so it is not the same as space used on disk.
    {#snippet aside()}
      {#if history?.total.files}
        <div class="text-[13px] tabular-nums text-muted-foreground">
          <span class="font-semibold text-foreground">{bytes(history.total.bytes)}</span> · {clips(history.total.files)}
        </div>
      {/if}
    {/snippet}
  </SectionHead>

  {#if error}
    <div class="mt-4 flex items-center gap-3 text-[13px] text-rec" role="alert">
      <span class="flex-1">Couldn't read the copy history: {error}</span>
      <Button size="sm" variant="outline" onclick={load}>Try again</Button>
    </div>
  {:else if !history}
    <p class="mt-4 text-[13px] text-muted-foreground" role="status">{inTauri ? "Reading…" : "Shown inside the Offload app."}</p>
  {:else if !history.total.files && !history.unavailable}
    <p class="mt-4 text-[13px] text-muted-foreground">Nothing copied yet. Each copy is counted here once it finishes.</p>
  {:else}
    {#if history.cameras.length}
      <ul class="mt-4 grid gap-1" use:animateList>
        {#each history.cameras as cam (cam.camera)}
          <li>
            <details class="group rounded-xl px-3 py-2.5 open:bg-black/[0.03] dark:open:bg-white/[0.04]">
              <summary class="flex cursor-pointer list-none items-center gap-3 [&::-webkit-details-marker]:hidden">
                <ChevronRight class="size-4 shrink-0 text-muted-foreground transition-transform group-open:rotate-90" aria-hidden="true" />
                <span class="min-w-0 flex-1">
                  <span class="block truncate text-[14px] font-medium">{cam.camera}</span>
                  <span class="mt-1.5 block h-1.5 overflow-hidden rounded-full bg-black/[0.06] dark:bg-white/[0.08]" aria-hidden="true">
                    <span class="block h-full rounded-full bg-primary" style:width="{Math.max(2, (cam.bytes / largest) * 100)}%"></span>
                  </span>
                </span>
                <span class="shrink-0 text-right tabular-nums">
                  <span class="block text-[14px] font-medium">{bytes(cam.bytes)}</span>
                  <span class="block text-[12px] text-muted-foreground">
                    {clips(cam.files)}{cam.folders > 1 ? ` · ${cam.folders} folders` : ""}
                  </span>
                </span>
              </summary>
              <div class="mt-3 pl-7">
                <div class="text-[11.5px] font-medium uppercase tracking-wide text-muted-foreground">By month shot</div>
                {#if cam.months.length > 1}
                  <!-- The chips below carry the same numbers for screen readers. -->
                  <div class="mt-2 h-28" aria-hidden="true">
                    {#await import("./MonthChart.svelte") then { default: MonthChart }}
                      <MonthChart months={byMonth(cam)} label={monthLabel} />
                    {/await}
                  </div>
                {/if}
                <ul class="mt-1.5 flex flex-wrap gap-1.5">
                  {#each cam.months as m (m.month)}
                    <li class="rounded-lg bg-black/[0.04] px-2 py-1 text-[12px] tabular-nums dark:bg-white/[0.06]">
                      <span class="font-medium">{monthLabel(m.month)}</span>
                      <span class="text-muted-foreground"> · {bytes(m.bytes)} · {clips(m.files)}</span>
                    </li>
                  {/each}
                  {#if cam.undated.files}
                    <li class="rounded-lg bg-black/[0.04] px-2 py-1 text-[12px] tabular-nums dark:bg-white/[0.06]">
                      <span class="font-medium">No date in name</span>
                      <span class="text-muted-foreground"> · {bytes(cam.undated.bytes)} · {clips(cam.undated.files)}</span>
                    </li>
                  {/if}
                </ul>
              </div>
            </details>
          </li>
        {/each}
      </ul>
    {/if}

    <div class="mt-4 text-[11.5px] font-medium uppercase tracking-wide text-muted-foreground">Save folders</div>
    <ul class="mt-1.5 grid gap-1">
      {#each history.folders as f (f.path)}
        <li class="flex items-center gap-3 rounded-xl px-3 py-2">
          {#if f.status === "unavailable"}
            <Unplug class="size-4 shrink-0 text-amber-600 dark:text-amber-400" aria-hidden="true" />
          {:else}
            <Folder class="size-4 shrink-0 text-muted-foreground" aria-hidden="true" />
          {/if}
          <span class="min-w-0 flex-1">
            <span class="block truncate text-[13.5px] font-medium">{f.name}</span>
            <span class="block truncate font-mono text-[11.5px] text-muted-foreground" title={f.path}>{f.display}</span>
          </span>
          {#if f.status === "ok"}
            <span class="shrink-0 text-right text-[12.5px] tabular-nums">
              {bytes(f.bytes)} <span class="text-muted-foreground">· {clips(f.files)}</span>
            </span>
            <Button size="sm" variant="ghost" onclick={() => api.reveal(f.path).catch((e) => toast.error(e.message))}>
              Show in {fileManager}
            </Button>
          {:else if f.status === "unavailable"}
            <span class="shrink-0 text-[12.5px] text-amber-700 dark:text-amber-300">Not connected, so not counted</span>
          {:else}
            <span class="shrink-0 text-[12.5px] text-rec">Its copy record can't be read</span>
          {/if}
        </li>
      {/each}
    </ul>
  {/if}
</section>
