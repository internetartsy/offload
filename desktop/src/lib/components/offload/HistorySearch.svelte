<script>
  import { toast } from "svelte-sonner";
  import Search from "@lucide/svelte/icons/search";
  import Unplug from "@lucide/svelte/icons/unplug";
  import { Button } from "$lib/components/ui/button/index.js";
  import { Badge } from "$lib/components/ui/badge/index.js";
  import { api, inTauri } from "$lib/native.js";
  import { bytes } from "$lib/format.js";
  import { fileManager } from "$lib/platform.js";
  import SectionHead from "./SectionHead.svelte";

  /**
   * Settings → Storage: find any clip Offload has copied. The engine keeps an
   * index of every save folder's record, so a clip on a drive that is not
   * plugged in still shows (marked so). Searching never moves or opens a clip.
   */
  let query = $state("");
  let result = $state(null);
  let searching = $state(false);

  async function search() {
    searching = true;
    try {
      result = await api.searchHistory(query);
    } catch (e) {
      toast.error(e.message);
    } finally {
      searching = false;
    }
  }

  async function show(path) {
    try {
      await api.reveal(path);
    } catch (e) {
      toast.error(e.message);
    }
  }
</script>

<section class="rounded-2xl border bg-card p-5 shadow-sm" aria-labelledby="history-search-title">
  <SectionHead icon={Search} title="Find a clip" id="history-search-title">
    Search every clip Offload has copied by file name, camera or folder, including ones on drives that aren't plugged in.
  </SectionHead>
  <form class="mt-3 flex flex-wrap gap-2" role="search" onsubmit={(e) => { e.preventDefault(); search(); }}>
    <label class="sr-only" for="history-query">Clip name, camera or folder</label>
    <input id="history-query" class="cloud-input min-w-0 flex-1" bind:value={query} placeholder="DJI_2026, Osmo 360, a folder…" autocomplete="off" spellcheck="false" disabled={!inTauri} />
    <Button size="sm" variant="outline" type="submit" disabled={!inTauri || searching}>{searching ? "Searching…" : "Search"}</Button>
  </form>

  {#if result}
    <p class="mt-3 text-small text-muted-foreground" role="status">
      {result.total === 0 ? "No copied clips match." : result.total > result.clips.length ? `Showing ${result.clips.length} of ${result.total} clips.` : `${result.total} ${result.total === 1 ? "clip" : "clips"}.`}
    </p>
    {#if result.clips.length}
      <ul class="mt-2 grid gap-1">
        {#each result.clips as clip (clip.folder + clip.camera + clip.remote)}
          <li class="flex items-center justify-between gap-3 rounded-xl px-3 py-2">
            <div class="min-w-0">
              <div class="flex flex-wrap items-center gap-2 text-help font-medium">
                <span class="truncate">{clip.name}</span>
                {#if clip.copies > 1}<Badge variant="info">{clip.copies} copies</Badge>{/if}
                {#if !clip.available}<Badge variant="muted"><Unplug class="mr-1 size-3" />Drive not connected</Badge>{/if}
              </div>
              <div class="truncate text-small tabular-nums text-muted-foreground">{clip.camera} · {bytes(clip.bytes)}</div>
            </div>
            {#if clip.available && clip.local}
              <Button size="sm" variant="ghost" onclick={() => show(clip.local)}>Show in {fileManager}</Button>
            {/if}
          </li>
        {/each}
      </ul>
    {/if}
  {/if}
</section>
