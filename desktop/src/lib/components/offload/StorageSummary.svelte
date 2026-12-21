<script>
  import HardDrive from "@lucide/svelte/icons/hard-drive";
  import Laptop from "@lucide/svelte/icons/laptop";
  import TriangleAlert from "@lucide/svelte/icons/triangle-alert";
  import { freeSpace } from "$lib/native.js";
  import { bytes } from "$lib/format.js";
  import { IsDocumentVisible } from "runed";

  /**
   * After connecting: what is on the card, what is chosen, and whether it fits
   * on this computer (keeping 1 GB spare, as the copy itself does).
   */
  let { files = [], destination = "", chosenBytes = 0, chosenCount = 0, copying = false } = $props();
  const RESERVE = 1e9;

  let free = $state(null);
  // While the window is hidden the free space isn't on screen, so it isn't
  // read; it is read again the moment the window comes back.
  const visible = new IsDocumentVisible();
  $effect(() => {
    if (!visible.current) return;
    let alive = true;
    let timer;
    async function read() {
      try {
        const value = await freeSpace(destination);
        if (alive) free = value;
      } catch {
        if (alive) free = null;
      }
      if (alive && copying) timer = setTimeout(read, 5000); // it shrinks as files land
    }
    read();
    return () => {
      alive = false;
      clearTimeout(timer);
    };
  });

  const cardBytes = $derived(files.reduce((n, f) => n + (f.size || 0), 0));
  const videos = $derived(files.filter((f) => f.kind === "video").length);
  const photos = $derived(files.length - videos);
  const usable = $derived(free == null ? null : Math.max(0, free - RESERVE));
  const fits = $derived(usable == null || chosenBytes <= usable);
  const share = $derived(free ? Math.min(100, (chosenBytes / free) * 100) : 0);
</script>

<div class="grid gap-3 border-b px-4 py-3 sm:grid-cols-2">
  <div class="flex items-start gap-3">
    <span class="flex size-8 shrink-0 items-center justify-center rounded-lg bg-background"><HardDrive class="size-4" /></span>
    <div class="min-w-0 text-[13px]">
      <div class="font-medium">On the camera</div>
      <div class="tabular-nums text-muted-foreground">
        {files.length} files · {bytes(cardBytes)}
        <span class="text-muted-foreground/70">({videos} videos{photos ? `, ${photos} photos` : ""})</span>
      </div>
    </div>
  </div>
  <div class="flex items-start gap-3">
    <span class="flex size-8 shrink-0 items-center justify-center rounded-lg bg-background"><Laptop class="size-4" /></span>
    <div class="min-w-0 flex-1 text-[13px]">
      <div class="flex items-baseline justify-between gap-2">
        <span class="font-medium">This computer</span>
        <span class="tabular-nums text-muted-foreground">{free == null ? "…" : `${bytes(free)} free`}</span>
      </div>
      <div class="mt-1.5 h-1.5 overflow-hidden rounded-full bg-muted" aria-hidden="true">
        <div class={["h-full rounded-full transition-all", fits ? "bg-primary" : "bg-rec"]} style="width: {share}%"></div>
      </div>
      <div class="mt-1 tabular-nums text-muted-foreground">
        {copying ? "Left to copy" : "Chosen"}: {chosenCount} file{chosenCount === 1 ? "" : "s"} · {bytes(chosenBytes)}
      </div>
    </div>
  </div>
  {#if !fits}
    <div class="flex items-start gap-2 rounded-lg bg-rec/10 px-3 py-2 text-[12.5px] text-rec sm:col-span-2" role="alert">
      <TriangleAlert class="mt-0.5 size-4 shrink-0" />
      <span>
        That's {bytes(chosenBytes - usable)} more than fits (Offload keeps 1 GB spare). Untick some clips, choose another
        folder or drive, or free up space. Offload stops cleanly before a file that won't fit.
      </span>
    </div>
  {/if}
</div>
