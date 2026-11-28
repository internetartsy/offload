<script>
  import Folder from "@lucide/svelte/icons/folder";
  import Plus from "@lucide/svelte/icons/plus";
  import * as Dialog from "$lib/components/ui/dialog/index.js";
  import * as RadioGroup from "$lib/components/ui/radio-group/index.js";
  import { Button } from "$lib/components/ui/button/index.js";
  import { api } from "$lib/native.js";
  import { landing, modeOf } from "$lib/filing.js";
  import LandingPath from "./LandingPath.svelte";

  /**
   * Asked before every transfer: where should this camera's files go?
   * Recent folders are one tap; "Choose another folder…" opens the system picker.
   */
  let { camera, onConfirm, onCancel } = $props();
  let open = $state(true);
  let places = $state(null);
  let selected = $state("");
  let busy = $state(false);
  let error = $state(null);

  // A failed read must not leave an empty dialog with a disabled button and
  // no reason: say what went wrong and offer to try again.
  async function load() {
    error = null;
    try {
      const p = await api.settings();
      places = p;
      selected = p.destination;
    } catch (e) {
      error = `Couldn't read your save folders: ${e?.message ?? e}`;
    }
  }
  load();

  function label(o, i) {
    if (i === 0) return "Last used";
    return o.path === places?.default ? "Default" : "Recent";
  }

  async function chooseOther() {
    busy = true;
    error = null;
    try {
      const next = await api.chooseDestination();
      places = next;
      if (!next.cancelled) selected = next.destination;
    } catch (e) {
      error = e.message;
    } finally {
      busy = false;
    }
  }

  // Folder layouts, in the order they are offered. `by_quality` stays the
  // default so an existing install keeps the folders it already has.
  const LAYOUTS = [
    ["by_quality", "By quality", "4K 60fps Landscape, 1080p 30fps Portrait, Photos\u2026"],
    ["by_date", "By date", "2026-10-14 \u2014 one folder per shoot day."],
    ["by_date_and_quality", "By date, then quality", "2026-10-14/4K 60fps Landscape"],
    ["flat", "No folders", "Every clip straight into the folder above."],
  ];

  // Before the first copy: the path a clip shot today would get, in the
  // folder and layout chosen above, so sorting is visible before it happens.
  const chosenFolder = $derived(places?.recent?.find((o) => o.path === selected)?.display ?? places?.display);
  const preview = $derived(places ? landing(chosenFolder, modeOf(places)) : []);

  async function setSortMode(mode) {
    places = { ...places, sort_mode: mode };
    try {
      places = await api.setSortMode(mode);
    } catch (e) {
      error = e.message;
    }
  }

  async function confirm() {
    busy = true;
    error = null;
    try {
      if (selected !== places.destination) await api.setDestination(selected);
      open = false;
      await onConfirm();
    } catch (e) {
      error = e.message;
      busy = false;
    }
  }
</script>

<Dialog.Root bind:open onOpenChange={(o) => !o && !busy && onCancel()}>
  <Dialog.Content class="gap-0 overflow-hidden rounded-2xl p-0 sm:max-w-md" showCloseButton={false}>
    <Dialog.Header class="px-5 pb-3 pt-5 text-left">
      <Dialog.Title class="text-dialog font-semibold tracking-tight">Where should the files go?</Dialog.Title>
      <Dialog.Description class="text-[13px]">
        New files from {camera.model || camera.name} are copied here. Files already in the folder are skipped.
      </Dialog.Description>
    </Dialog.Header>

    {#if places}
      <RadioGroup.Root bind:value={selected} class="max-h-72 gap-0 overflow-y-auto px-2" aria-label="Save folder">
        {#each places.recent as o, i (o.path)}
          <label
            class={["flex cursor-pointer items-center gap-3 rounded-lg px-3 py-2.5 transition-colors", o.path === selected ? "bg-muted" : "hover:bg-muted/60"]}
            title={o.path}
          >
            <Folder class="size-4 shrink-0 text-muted-foreground" />
            <span class="min-w-0 flex-1">
              <span class="flex items-baseline gap-2">
                <span class="truncate text-[14px] font-medium">{o.path.split("/").filter(Boolean).pop()}</span>
                <span class="shrink-0 text-[11px] text-muted-foreground">{label(o, i)}</span>
              </span>
              <!-- rtl keeps the END of a long path visible; bdi stops it reordering -->
              <span class="block truncate text-left font-mono text-[11.5px] text-muted-foreground" style="direction: rtl"><bdi>{o.display}</bdi></span>
            </span>
            <RadioGroup.Item value={o.path} />
          </label>
        {/each}
      </RadioGroup.Root>
      <!-- `can_choose` is false on a tablet, where there is no path outside the
           app to pick; the recent folders and the default still work. -->
      {#if places.can_choose}
        <div class="px-2">
          <button
            class="mt-1 flex w-full items-center gap-3 rounded-lg px-3 py-2.5 text-left text-[13px] font-medium hover:bg-muted/60 disabled:opacity-50"
            onclick={chooseOther}
            disabled={busy}
          >
            <Plus class="size-4 shrink-0" /> Choose another folder…
          </button>
        </div>
      {/if}

      <div class="mx-5 mt-3 rounded-lg border p-3">
        <span class="block text-[13px] font-medium">Folders inside the save folder</span>
        <div class="mt-2 grid gap-1.5">
          {#each LAYOUTS as [value, title, detail] (value)}
            <label class="flex cursor-pointer items-start gap-2.5 rounded-md p-1.5 hover:bg-muted/60">
              <input
                type="radio"
                name="sort-mode"
                class="mt-1 accent-primary"
                checked={modeOf(places) === value}
                onchange={() => setSortMode(value)}
              />
              <span>
                <span class="block text-[12.5px] font-medium">{title}</span>
                <span class="mt-0.5 block font-mono text-[11.5px] leading-snug text-muted-foreground">{detail}</span>
              </span>
            </label>
          {/each}
        </div>
        <LandingPath parts={preview} class="mt-2.5" />
        <span class="mt-2 block text-[11.5px] leading-snug text-muted-foreground">
          Folders are created when needed and reused after. Changing this only
          affects the next copy; nothing already saved is moved.
        </span>
      </div>
    {/if}

    {#if error}
      <p class="flex items-center gap-2 px-5 pt-2 text-[12px] text-rec" role="alert">
        <span class="flex-1">{error}</span>
        {#if !places}<Button size="sm" variant="outline" onclick={load}>Try again</Button>{/if}
      </p>
    {/if}

    <Dialog.Footer class="mt-3 flex-row justify-end gap-2 border-t bg-card px-5 py-3">
      <Button variant="ghost" onclick={onCancel} disabled={busy}>Cancel</Button>
      <Button onclick={confirm} disabled={!selected || busy}>Start copying</Button>
    </Dialog.Footer>
  </Dialog.Content>
</Dialog.Root>
