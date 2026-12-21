<script>
  import { fileManager, os } from "$lib/platform.js";
  import { toast } from "svelte-sonner";
  import GripVertical from "@lucide/svelte/icons/grip-vertical";
  import { Badge } from "$lib/components/ui/badge/index.js";
  import { Button } from "$lib/components/ui/button/index.js";
  import { Checkbox } from "$lib/components/ui/checkbox/index.js";
  import { Progress } from "$lib/components/ui/progress/index.js";
  import { api } from "$lib/native.js";
  import { bytes } from "$lib/format.js";
  import { groupByDay } from "$lib/shootDays.js";
  import StorageSummary from "./StorageSummary.svelte";
  import { createVirtualizer } from "@tanstack/svelte-virtual";
  import NumberFlow from "@number-flow/svelte";
  import { telemetryOf, telemetryTags } from "$lib/telemetry.js";
  import { matchFiles, typingIn } from "$lib/search.js";
  import { tinykeys } from "tinykeys";

  /**
   * The camera's files. While choosing: tick what to download. While copying:
   * Stop / Resume / Get on each row. Afterwards: Show in the file browser.
   */
  let { files = [], phase, destination = "" } = $props();
  const choosing = $derived(phase === "choosing");
  const copying = $derived(phase === "copying");

  const FILTERS = [["all", "All"], ["new", "New"], ["done", "Copied"], ["skipped", "Already here"]];
  const STATUS = {
    queued: ["Waiting", "muted"],
    copying: ["Copying", "info"],
    done: ["Copied", "success"],
    skipped: ["Already here", "muted"],
    error: ["Failed", "destructive"],
    stopped: ["Stopped", "muted"],
    unselected: ["Not chosen", "muted"],
  };
  const RES_ORDER = ["4K", "3K", "2.7K", "1080p"];

  let filter = $state("all");
  let resolution = $state(null);
  let fps = $state(null);

  // Resolution and frame rate come from the camera's file list. Colour
  // profile (D-Log …) is not in it, so it is not offered as a filter.
  const formatOf = (f) =>
    [f.slow_motion ? "Slow motion" : null, f.resolution_label, f.fps ? `${f.fps} fps` : null].filter(Boolean).join(" · ");
  const uniq = (key) => [...new Set(files.map((f) => f[key]).filter((v) => v != null))];
  const resolutions = $derived(
    uniq("resolution_label").sort((a, b) => (RES_ORDER.indexOf(a) + 1 || 99) - (RES_ORDER.indexOf(b) + 1 || 99)),
  );
  const rates = $derived(uniq("fps").sort((a, b) => a - b));
  let query = $state("");
  let searchBox = $state(null);
  const found = $derived(matchFiles(files, query));
  const counts = $derived({
    all: found.length,
    new: found.filter((f) => f.status !== "skipped").length,
    done: found.filter((f) => f.status === "done").length,
    skipped: found.filter((f) => f.status === "skipped").length,
  });
  const shown = $derived(
    found.filter(
      (f) =>
        (filter === "all" ? true : filter === "new" ? f.status !== "skipped" : f.status === filter) &&
        (resolution == null || f.resolution_label === resolution) &&
        (fps == null || f.fps === fps),
    ),
  );

  // Choosing: every new file starts ticked; files already here can't be picked.
  const choosable = $derived(files.filter((f) => f.status === "queued"));
  let picked = $state(new Set());
  let touched = $state(false);
  $effect(() => {
    if (choosing && !touched) picked = new Set(choosable.map((f) => f.path));
  });
  function toggle(path) {
    touched = true;
    // eslint-disable-next-line svelte/prefer-svelte-reactivity -- a fresh Set is assigned whole; it is never changed in place
    const next = new Set(picked);
    next.has(path) ? next.delete(path) : next.add(path);
    picked = next;
  }
  const shownChoosable = $derived(shown.filter((f) => f.status === "queued"));
  const allShownPicked = $derived(shownChoosable.length > 0 && shownChoosable.every((f) => picked.has(f.path)));
  function pickShown(on) {
    touched = true;
    // eslint-disable-next-line svelte/prefer-svelte-reactivity -- a fresh Set is assigned whole; it is never changed in place
    const next = new Set(picked);
    shownChoosable.forEach((f) => (on ? next.add(f.path) : next.delete(f.path)));
    picked = next;
  }
  // Shoot days, newest first, so a whole day can be ticked at once.
  const groups = $derived(groupByDay(shown));
  const dayChoosable = (g) => g.files.filter((f) => f.status === "queued");
  const dayAllPicked = (g) => dayChoosable(g).length > 0 && dayChoosable(g).every((f) => picked.has(f.path));
  function pickDay(g, on) {
    touched = true;
    // eslint-disable-next-line svelte/prefer-svelte-reactivity -- a fresh Set is assigned whole; it is never changed in place
    const next = new Set(picked);
    dayChoosable(g).forEach((f) => (on ? next.add(f.path) : next.delete(f.path)));
    picked = next;
  }
  const dayBytes = (g) => g.files.reduce((n, f) => n + (f.size || 0), 0);

  const pickedFiles = $derived(choosable.filter((f) => picked.has(f.path)));
  const pickedBytes = $derived(pickedFiles.reduce((n, f) => n + (f.size || 0), 0));
  // While copying, what is still to come (queued, plus the rest of the current file).
  const remaining = $derived(files.filter((f) => f.status === "queued" || f.status === "copying"));
  const remainingBytes = $derived(remaining.reduce((n, f) => n + Math.max(0, (f.size || 0) - (f.received || 0)), 0));

  let sending = $state(false);
  async function download() {
    sending = true;
    try {
      await api.select(pickedFiles.map((f) => f.path));
    } catch (e) {
      toast.error(e.message);
    } finally {
      sending = false;
    }
  }

  let pending = $state(null);
  async function act(fn, path) {
    pending = path;
    try {
      await fn(path);
    } catch (e) {
      toast.error(e.message);
    } finally {
      pending = null;
    }
  }

  // A copied clip opens in a player or on a map; both load only when asked.
  let preview = $state(null);
  let mapped = $state(null);
  /** The photo viewer: every copied JPEG/PNG in this list, opened at one. */
  let viewing = $state(null);
  const VIEWABLE = new Set(["jpg", "jpeg", "png"]);
  /** Dragging files out only works on Mac, Windows and Ubuntu. */
  const desktop = os === "macos" || os === "windows" || os === "linux";
  /** @param {any} f */
  const viewable = (f) => f.status === "done" && f.local && f.kind === "photo" && VIEWABLE.has(String(f.ext).toLowerCase());
  /** @param {any} f */
  function view(f) {
    const photos = files.filter(viewable);
    viewing = { paths: photos.map((p) => p.local), start: Math.max(0, photos.indexOf(f)) };
  }

  // Keyboard: Ctrl/Cmd+F (or /) searches, Ctrl/Cmd+A ticks every file shown,
  // Ctrl/Cmd+Enter starts the download. None of them fire while typing.
  $effect(() => {
    const unless = (fn) => (e) => {
      if (typingIn(e.target)) return;
      e.preventDefault();
      fn();
    };
    return tinykeys(window, {
      "$mod+f": (e) => {
        e.preventDefault();
        searchBox?.focus();
      },
      "/": unless(() => searchBox?.focus()),
      "$mod+a": (e) => {
        if (!choosing || typingIn(e.target)) return;
        e.preventDefault();
        pickShown(true);
      },
      "$mod+Enter": (e) => {
        if (!choosing || !pickedFiles.length || sending) return;
        e.preventDefault();
        download();
      },
    });
  });

  // A card can hold thousands of clips. Past VIRTUAL_FROM rows only the rows
  // in view are in the page (TanStack Virtual); below it the list renders as
  // before, with the shoot-day headers pinned while scrolling.
  const VIRTUAL_FROM = 150;
  const rows = $derived(
    groups.flatMap((g) => [
      ...(g.label ? [{ day: g, key: `day:${g.key}` }] : []),
      ...g.files.map((f) => ({ file: f, key: f.path })),
    ]),
  );
  const big = $derived(rows.length > VIRTUAL_FROM);
  let scroller = $state(null);
  const virtualizer = createVirtualizer({ count: 0, getScrollElement: () => scroller, estimateSize: () => 52, overscan: 8 });
  $effect(() => {
    $virtualizer.setOptions({ count: big ? rows.length : 0, getItemKey: (i) => rows[i]?.key ?? i });
  });
  const measure = (node) => {
    $virtualizer.measureElement(node);
  };

  const chip = (active) => [
    "rounded-md border px-2 py-0.5 text-[12px] font-medium tabular-nums transition-colors",
    active ? "border-primary bg-primary text-primary-foreground" : "border-border text-muted-foreground hover:border-foreground/40",
  ];
</script>

<div class="overflow-hidden rounded-xl bg-card">
  {#if choosing || copying}
    <StorageSummary
      {files}
      {destination}
      copying={copying}
      chosenBytes={choosing ? pickedBytes : remainingBytes}
      chosenCount={choosing ? pickedFiles.length : remaining.length}
    />
  {/if}
  <div class="flex items-center gap-2 border-b px-3 py-2">
    <input
      bind:this={searchBox}
      bind:value={query}
      type="search"
      placeholder="Search by name or day"
      aria-label="Search files by name or shoot day"
      class="h-8 min-w-0 flex-1 rounded-md border bg-background px-2.5 text-[13px] outline-none placeholder:text-muted-foreground focus-visible:ring-2 focus-visible:ring-ring"
      onkeydown={(e) => e.key === "Escape" && (query = "")}
    />
    {#if query}
      <span class="whitespace-nowrap text-[12px] tabular-nums text-muted-foreground">{found.length} found</span>
    {/if}
  </div>
  <div class="flex items-center gap-1 overflow-x-auto border-b px-2 py-1.5">
    {#each FILTERS as [key, label] (key)}
      <button
        class={["whitespace-nowrap rounded-md px-2.5 py-1 text-[13px] font-medium transition-colors", filter === key ? "bg-background text-foreground" : "text-muted-foreground hover:text-foreground"]}
        onclick={() => (filter = key)}
      >
        {label}<span class="ml-1.5 tabular-nums text-muted-foreground/70">{counts[key]}</span>
      </button>
    {/each}
  </div>

  {#if resolutions.length || rates.length}
    <div class="flex flex-wrap items-center gap-x-4 gap-y-1.5 border-b px-3 py-2">
      {#if resolutions.length}
        <div class="flex items-center gap-1.5" role="group" aria-label="Resolution">
          <span class="mr-0.5 text-[12px] text-muted-foreground">Resolution</span>
          <button class={chip(resolution == null)} onclick={() => (resolution = null)}>Any</button>
          {#each resolutions as v (v)}
            <button class={chip(resolution === v)} onclick={() => (resolution = resolution === v ? null : v)}>{v}</button>
          {/each}
        </div>
      {/if}
      {#if rates.length}
        <div class="flex items-center gap-1.5" role="group" aria-label="Frame rate">
          <span class="mr-0.5 text-[12px] text-muted-foreground">Frame rate</span>
          <button class={chip(fps == null)} onclick={() => (fps = null)}>Any</button>
          {#each rates as v (v)}
            <button class={chip(fps === v)} onclick={() => (fps = fps === v ? null : v)}>{v} fps</button>
          {/each}
        </div>
      {/if}
    </div>
  {/if}

  {#if choosing}
    <div class="flex items-center gap-3 border-b px-4 py-2">
      <label class="flex cursor-pointer items-center gap-2 text-[13px] font-medium">
        <Checkbox checked={allShownPicked} onCheckedChange={() => pickShown(!allShownPicked)} disabled={!shownChoosable.length} />
        {allShownPicked ? "Untick" : "Tick"} {shown.length === files.length ? "all" : "these"} ({shownChoosable.length})
      </label>
      {#if picked.size}
        <button class="text-[12px] text-muted-foreground hover:text-foreground" onclick={() => { touched = true; picked = new Set(); }}>
          Clear
        </button>
      {/if}
    </div>
  {/if}

  {#snippet dayRow(g)}
          {#if choosing}
            <Checkbox
              checked={dayAllPicked(g)}
              onCheckedChange={() => pickDay(g, !dayAllPicked(g))}
              disabled={!dayChoosable(g).length}
              aria-label="Download every new clip from {g.label}"
            />
          {/if}
          <span class="text-[12px] font-semibold">{g.label}</span>
          <span class="text-[12px] tabular-nums text-muted-foreground">
            {g.files.length} {g.files.length === 1 ? "clip" : "clips"} · {bytes(dayBytes(g))}
          </span>
  {/snippet}

  {#snippet fileRow(f)}
      {@const base = choosing && f.status === "queued" ? (picked.has(f.path) ? ["Chosen", "info"] : ["Not chosen", "muted"]) : STATUS[f.status] || STATUS.queued}
      <!-- Only a copy whose received bytes were hashed and matched against the saved
           file reads "Verified"; a resumed one stays "Copied". -->
      {@const [label, tone] = f.status === "done" && f.verified ? ["Verified", "success"] : base}
      {@const canStop = copying && (f.status === "queued" || f.status === "copying")}
      {@const canResume = copying && ["stopped", "unselected", "error"].includes(f.status)}

        <div class="flex items-center gap-3">
          {#if choosing}
            <Checkbox
              checked={f.status === "queued" && picked.has(f.path)}
              onCheckedChange={() => toggle(f.path)}
              disabled={f.status !== "queued"}
              aria-label="Download {f.name}"
            />
          {/if}
          {#if f.local && f.status === "done" && desktop}
            <!-- Drag the copied file into Finder, Explorer or an editor; the
                 engine checks it is in a save folder and copies, never moves. -->
            <span
              role="button"
              tabindex="-1"
              draggable="true"
              class="-mx-1 cursor-grab text-muted-foreground active:cursor-grabbing"
              title="Drag {f.name} into another app"
              aria-label="Drag {f.name} into another app"
              ondragstart={(e) => {
                e.preventDefault();
                api.dragOut(f.local).catch((err) => toast.error(err.message));
              }}
            ><GripVertical class="size-3.5" /></span>
          {/if}
          <span class={["w-10 shrink-0 rounded-md py-0.5 text-center font-mono text-[10px] font-medium uppercase", f.kind === "video" ? "bg-primary text-primary-foreground" : "bg-background text-muted-foreground"]}>
            {f.ext || "file"}
          </span>
          <span class="min-w-[7rem] flex-1">
            <span class="block truncate font-mono text-[12.5px]" title={f.path}>{f.name}</span>
            <!-- narrow windows: format and size under the name instead of in columns -->
            <span class="block truncate text-[11.5px] tabular-nums text-muted-foreground md:hidden">
              {[formatOf(f), bytes(f.size)].filter(Boolean).join(" · ")}
            </span>
          </span>
          {#if formatOf(f)}
            <span class="hidden whitespace-nowrap text-[12px] tabular-nums text-muted-foreground md:block">{formatOf(f)}</span>
          {/if}
          <span class="hidden w-24 text-right text-[12px] tabular-nums text-muted-foreground md:block">
            {f.status === "stopped" && f.received ? `${bytes(f.received)} / ` : ""}{bytes(f.size)}
          </span>
          {#if phase === "done" && f.status === "done" && f.local && f.kind === "video"}
            <!-- Read after the copy, not during it, so it never slows a transfer. -->
            {#await telemetryOf(f.local) then t}
              {#each telemetryTags(t) as tag (tag)}
                <Badge variant="muted" class="hidden md:inline-flex" title={tag === "Gyro" ? "Has motion data, so Gyroflow can stabilise it" : "Has GPS positions"}>{tag}</Badge>
              {/each}
              {#if t?.gps_points > 0}
                <Button variant="ghost" size="xs" onclick={() => (mapped = f)} title="Show the route of {f.name} on a map">Map</Button>
              {/if}
            {/await}
            <Button variant="ghost" size="xs" onclick={() => (preview = f)} title="Play {f.name}">Play</Button>
          {/if}
          {#if phase === "done" && viewable(f)}
            <Button variant="ghost" size="xs" onclick={() => view(f)} title="View {f.name}">View</Button>
          {/if}
          <Badge variant={tone} class="justify-center sm:w-[88px]">{label}</Badge>
          {#if canStop}
            <Button variant="ghost" size="xs" class="w-14" disabled={pending === f.path} onclick={() => act(api.stopFile, f.path)} title="Stop {f.name}">Stop</Button>
          {:else if canResume}
            <Button variant="ghost" size="xs" class="w-14" disabled={pending === f.path} onclick={() => act(api.resumeFile, f.path)} title="Download {f.name}">
              {f.status === "stopped" ? "Resume" : "Get"}
            </Button>
          {:else if f.local && (f.status === "done" || f.status === "skipped")}
            <Button variant="ghost" size="xs" class="w-14" onclick={() => api.reveal(f.local).catch((e) => toast.error(e.message))} title="Show in {fileManager}">Show</Button>
          {:else}
            <span class="hidden w-14 shrink-0 sm:block"></span>
          {/if}
        </div>
        {#if f.status === "copying"}<Progress value={f.size ? (f.received / f.size) * 100 : 0} class="mt-2" />{/if}
        {#if f.error}<div class="mt-1 text-[12px] text-rec">{f.error}</div>{/if}
  {/snippet}

  {#if big}
    <div bind:this={scroller} class="max-h-[360px] overflow-y-auto">
      <ul class="relative" style:height="{$virtualizer.getTotalSize()}px">
        {#each $virtualizer.getVirtualItems() as item (item.key)}
          {@const r = rows[item.index]}
          {#if r}
            <li
              data-index={item.index}
              use:measure
              class={["absolute left-0 top-0 w-full border-b", r.day ? "flex items-center gap-3 bg-card px-4 py-1.5" : "px-4 py-2.5"]}
              style:transform="translateY({item.start}px)"
            >
              {#if r.day}{@render dayRow(r.day)}{:else}{@render fileRow(r.file)}{/if}
            </li>
          {/if}
        {/each}
      </ul>
    </div>
  {:else}
  <ul class="max-h-[360px] divide-y overflow-y-auto">
    {#if shown.length === 0}
      <li class="px-4 py-8 text-center text-[13px] text-muted-foreground">Nothing here.</li>
    {/if}
    {#each groups as g (g.key)}
      {#if g.label}
        <li class="sticky top-0 z-10 flex items-center gap-3 bg-card/95 px-4 py-1.5 backdrop-blur">{@render dayRow(g)}</li>
      {/if}
    {#each g.files as f (f.path)}
      <li class="px-4 py-2.5">{@render fileRow(f)}</li>
    {/each}
    {/each}
  </ul>
  {/if}

  {#if choosing}
    <div class="flex items-center gap-3 border-t bg-background/70 px-4 py-3">
      <div class="min-w-0 flex-1 text-[13px] tabular-nums text-muted-foreground">
        <span class="font-medium text-foreground"><NumberFlow value={pickedFiles.length} /></span> of {choosable.length} new files · {bytes(pickedBytes)}
      </div>
      <Button onclick={download} disabled={!pickedFiles.length || sending}>Download {pickedFiles.length || ""}</Button>
    </div>
  {/if}
</div>

{#if preview}
  {#await import("./ClipPreview.svelte") then { default: ClipPreview }}
    <ClipPreview path={preview.local} name={preview.name} onClose={() => (preview = null)} />
  {/await}
{/if}
{#if viewing}
  {#await import("./PhotoViewer.svelte") then { default: PhotoViewer }}
    <PhotoViewer paths={viewing.paths} start={viewing.start} onClose={() => (viewing = null)} />
  {/await}
{/if}
{#if mapped}
  {#await import("./ClipMap.svelte") then { default: ClipMap }}
    <ClipMap path={mapped.local} name={mapped.name} onClose={() => (mapped = null)} />
  {/await}
{/if}
