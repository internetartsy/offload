<script>
  import { fileManager } from "$lib/platform.js";
  import Folder from "@lucide/svelte/icons/folder";
  import FolderTree from "@lucide/svelte/icons/folder-tree";
  import HardDrive from "@lucide/svelte/icons/hard-drive";
  import ShieldCheck from "@lucide/svelte/icons/shield-check";
  import Bluetooth from "@lucide/svelte/icons/bluetooth";
  import Camera from "@lucide/svelte/icons/camera";
  import Info from "@lucide/svelte/icons/info";
  import Check from "@lucide/svelte/icons/check";
  import TriangleAlert from "@lucide/svelte/icons/triangle-alert";
  import MessageSquare from "@lucide/svelte/icons/message-square";
  import RefreshCw from "@lucide/svelte/icons/refresh-cw";
  import * as Dialog from "$lib/components/ui/dialog/index.js";
  import * as Tabs from "$lib/components/ui/tabs/index.js";
  import * as RadioGroup from "$lib/components/ui/radio-group/index.js";
  import { Button } from "$lib/components/ui/button/index.js";
  import { Badge } from "$lib/components/ui/badge/index.js";
  import { Switch } from "$lib/components/ui/switch/index.js";
  import { api, freeSpace, inTauri } from "$lib/native.js";
  import { bytes } from "$lib/format.js";
  import { toast } from "svelte-sonner";
  import { checkForUpdate } from "$lib/updates.js";

  /**
   * Settings: where files go (and an optional second copy), how they're
   * sorted, Bluetooth and the cameras Offload works with, version and updates.
   * Everything here is read from and saved to the engine; nothing is for show.
   */
  let { onClose, version = "2.0.0", capabilities = null, onOpenFeedback = () => {} } = $props();

  let open = $state(true);
  let tab = $state("files");
  let places = $state(null);
  let freeBytes = $state(null);
  let busy = $state(false);
  let checkingUpdate = $state(false);

  const permission = $derived(capabilities?.bluetooth_permission || "unknown");
  const PERMISSION = {
    granted: { label: "Allowed", tone: "success" },
    denied: { label: "Not allowed", tone: "destructive" },
    restricted: { label: "Restricted", tone: "destructive" },
    not_determined: { label: "Not asked yet", tone: "warning" },
    unavailable: { label: "Unavailable", tone: "warning" },
    unknown: { label: "Unknown", tone: "outline" },
  };
  const bt = $derived(PERMISSION[permission] || { label: permission, tone: "outline" });

  // Mirrors `models.rs`: only bodies the engine pairs with. `tested` = a full
  // copy has run on real hardware.
  const CAMERAS = [
    { family: "Osmo Pocket", models: [["Pocket 4 Pro", true], ["Pocket 4", false], ["Pocket 3", false]] },
    { family: "Osmo Action", models: [["Action 6", false], ["Action 5 Pro", false], ["Action 4", false]] },
    { family: "Osmo Nano", models: [["Nano", false]] },
  ];

  const LAYOUTS = [
    { id: "by_quality", title: "By quality", desc: "One folder per resolution, frame rate and orientation.", example: ["4K 60fps Landscape", "DJI_0001.MP4"] },
    { id: "by_date", title: "By day", desc: "One folder per shoot day.", example: ["2026-11-20", "DJI_0001.MP4"] },
    { id: "by_date_and_quality", title: "By day, then quality", desc: "Each shoot day, split by quality.", example: ["2026-11-20", "4K 60fps", "DJI_0001.MP4"] },
    { id: "flat", title: "No folders", desc: "Every clip straight into the save folder.", example: ["DJI_0001.MP4"] },
  ];

  /** Run an engine call with the buttons disabled; any error becomes a toast. */
  async function act(fn, done) {
    busy = true;
    try {
      const next = await fn();
      if (next && !next.cancelled) {
        places = next;
        if (done) toast.success(done);
      }
      return next;
    } catch (e) {
      toast.error(e.message);
    } finally {
      busy = false;
    }
  }

  async function refreshFree() {
    if (!places?.destination) return;
    try {
      freeBytes = await freeSpace(places.destination);
    } catch {
      freeBytes = null;
    }
  }

  async function load() {
    await act(() => api.settings());
    refreshFree();
  }
  load();

  const chooseFolder = () => act(() => api.chooseDestination(), "Save folder changed").then(refreshFree);
  const useFolder = (path) => act(() => api.setDestination(path), "Save folder changed").then(refreshFree);
  const chooseSecond = () => act(() => api.chooseSecondaryDestination(), "Clips will also be copied there");
  const clearSecond = () => act(() => api.setSecondaryDestination(null), "Second copy turned off");
  const setVerify = (on) => act(() => api.setVerifyCopies(on), on ? "Copies will be checked" : "Copies won't be checked");
  const setLayout = (mode) => act(() => api.setSortMode(mode), "Folder layout changed");

  async function reveal() {
    try {
      await api.reveal();
    } catch (e) {
      toast.error(e.message);
    }
  }

  async function openBluetoothSettings() {
    try {
      await api.openBluetoothSettings();
    } catch (e) {
      toast.error(e.message);
    }
  }

  async function checkUpdates() {
    checkingUpdate = true;
    try {
      const update = await checkForUpdate();
      if (update) toast.info(`Version ${update.version} is available.`);
      else toast.success(`Offload ${version} is up to date.`);
    } catch {
      toast.error("Couldn't check for updates. Are you online?");
    } finally {
      checkingUpdate = false;
    }
  }

  const TABS = [
    { id: "files", label: "Files", icon: Folder },
    { id: "layout", label: "Folders", icon: FolderTree },
    { id: "camera", label: "Camera", icon: Camera },
    { id: "about", label: "About", icon: Info },
  ];
</script>

{#snippet heading(title, hint)}
  <div class="mb-2">
    <h3 class="text-[13px] font-semibold">{title}</h3>
    {#if hint}<p class="mt-0.5 text-[12px] text-muted-foreground">{hint}</p>{/if}
  </div>
{/snippet}

{#snippet folderRow(icon, path, display, sub, tone = "primary")}
  {@const Icon = icon}
  <div class="flex items-center gap-3">
    <span
      class={[
        "grid size-9 shrink-0 place-items-center rounded-lg",
        tone === "primary" && "bg-primary/10 text-primary",
        tone === "ok" && "bg-emerald-500/10 text-emerald-600 dark:text-emerald-400",
        tone === "warn" && "bg-amber-500/15 text-amber-700 dark:text-amber-300",
      ]}
    >
      <Icon class="size-4" />
    </span>
    <div class="min-w-0 flex-1">
      <div class="truncate font-mono text-[12.5px]" title={path}>{display}</div>
      {#if sub}<div class="mt-0.5 text-[11.5px] text-muted-foreground">{sub}</div>{/if}
    </div>
  </div>
{/snippet}

<Dialog.Root bind:open onOpenChange={(o) => !o && onClose()}>
  <Dialog.Content class="flex h-[min(85vh,600px)] flex-col gap-0 overflow-hidden rounded-2xl p-0 sm:max-w-[540px]">
    <Dialog.Header class="px-6 pb-3 pt-5">
      <Dialog.Title class="text-[17px] font-semibold tracking-tight">Settings</Dialog.Title>
      <Dialog.Description class="text-[12.5px] text-muted-foreground">Changes save as you make them.</Dialog.Description>
    </Dialog.Header>

    <Tabs.Root bind:value={tab} class="flex min-h-0 flex-1 flex-col gap-0">
      <div class="px-6 pb-3">
        <Tabs.List class="grid h-9 w-full grid-cols-4">
          {#each TABS as t (t.id)}
            {@const Icon = t.icon}
            <Tabs.Trigger value={t.id} class="gap-1.5 text-[12px]"><Icon class="size-3.5" />{t.label}</Tabs.Trigger>
          {/each}
        </Tabs.List>
      </div>

      <div class="min-h-0 flex-1 overflow-y-auto border-t px-6 py-5">
        <Tabs.Content value="files" class="space-y-6">
          <section>
            {@render heading("Save folder", "Where clips land when they come off the camera.")}
            <div class="space-y-3 rounded-xl border bg-card p-3.5">
              {@render folderRow(
                Folder,
                places?.destination || "",
                places?.display || places?.destination || "…",
                freeBytes != null ? `${bytes(freeBytes)} free` : null,
              )}
              <div class="flex flex-wrap items-center gap-2 border-t pt-3">
                <Button size="sm" onclick={chooseFolder} disabled={busy}>Choose folder…</Button>
                <Button size="sm" variant="outline" onclick={reveal}>Show in {fileManager}</Button>
                {#if places && places.destination !== places.default}
                  <Button size="sm" variant="ghost" onclick={() => useFolder(places.default)} disabled={busy}>Use default</Button>
                {/if}
              </div>
            </div>

            {#if places?.recent?.length > 1}
              <div class="mt-3 divide-y overflow-hidden rounded-xl border bg-card">
                {#each places.recent as r (r.path)}
                  {@const current = r.path === places.destination}
                  <button
                    class="flex w-full items-center gap-2.5 px-3.5 py-2 text-left transition-colors hover:bg-muted/50 disabled:opacity-60"
                    onclick={() => useFolder(r.path)}
                    disabled={busy || current}
                    aria-current={current}
                  >
                    <span class="grid size-4 shrink-0 place-items-center">{#if current}<Check class="size-4 text-primary" />{/if}</span>
                    <span class="min-w-0 flex-1 truncate font-mono text-[12px]" title={r.path}>{r.display}</span>
                    {#if r.path === places.default}<Badge variant="outline" class="text-[10px]">Default</Badge>{/if}
                  </button>
                {/each}
              </div>
            {/if}
          </section>

          <section>
            {@render heading("Check each copy", "Reads every saved clip back and compares it with what the camera sent, so a damaged copy is fetched again. Adds about a second per GB.")}
            <label class="flex items-center gap-3 rounded-xl border bg-card p-3.5">
              <ShieldCheck class="size-4 shrink-0 text-muted-foreground" />
              <span class="min-w-0 flex-1 text-[12.5px]">
                {#if !places}
                  …
                {:else if places.verify_copies}
                  On. Checked clips are marked Verified.
                  <span class="mt-0.5 block text-muted-foreground">A clip that resumed part-way is saved, but can't be checked.</span>
                {:else}
                  Off. Clips are saved without the check.
                {/if}
              </span>
              <Switch
                checked={!!places?.verify_copies}
                onCheckedChange={(on) => setVerify(on)}
                disabled={busy || !places}
                aria-label="Check each copy"
              />
            </label>
          </section>

          <section>
            {@render heading("Second copy", "Also copy each clip to another drive, such as a shuttle SSD or a NAS. It's copied from this computer, not the camera, so it costs no camera battery.")}
            <div class="space-y-3 rounded-xl border bg-card p-3.5">
              {#if places?.secondary_destination}
                {@render folderRow(
                  HardDrive,
                  places.secondary_destination,
                  places.secondary_display || places.secondary_destination,
                  places.secondary_connected ? "Each clip is copied here too, in the same folders." : "Not connected. Plug it in before you copy, or clips go to the save folder only.",
                  places.secondary_connected ? "ok" : "warn",
                )}
                <div class="flex flex-wrap items-center gap-2 border-t pt-3">
                  <Button size="sm" variant="outline" onclick={chooseSecond} disabled={busy}>Change drive…</Button>
                  <Button size="sm" variant="ghost" onclick={clearSecond} disabled={busy}>Turn off</Button>
                </div>
              {:else}
                <div class="flex items-center justify-between gap-3">
                  <span class="text-[12.5px] text-muted-foreground">Off</span>
                  <Button size="sm" variant="outline" onclick={chooseSecond} disabled={busy}><HardDrive />Choose drive…</Button>
                </div>
              {/if}
            </div>
          </section>
        </Tabs.Content>

        <Tabs.Content value="layout">
          {@render heading("Folder layout", "How clips are sorted inside the save folder. Applies to the next copy.")}
          <RadioGroup.Root value={places?.sort_mode || "by_quality"} onValueChange={setLayout} class="gap-2">
            {#each LAYOUTS as item (item.id)}
              {@const chosen = (places?.sort_mode || "by_quality") === item.id}
              <label
                class={[
                  "flex cursor-pointer items-start gap-3 rounded-xl border p-3.5 transition-colors",
                  chosen ? "border-primary bg-primary/5" : "hover:bg-muted/40",
                ]}
              >
                <RadioGroup.Item value={item.id} class="mt-0.5" disabled={busy} />
                <div class="min-w-0 flex-1">
                  <div class="text-[13px] font-medium">{item.title}</div>
                  <p class="mt-0.5 text-[12px] text-muted-foreground">{item.desc}</p>
                  <div class="mt-2 flex flex-wrap items-center gap-1 font-mono text-[11px] text-muted-foreground">
                    <span>{places?.display?.split("/").pop() || "Offload"}</span>
                    {#each item.example as part, i (i)}
                      <span class="text-muted-foreground/50">/</span>
                      <span class={i === item.example.length - 1 ? "" : "rounded bg-muted px-1.5 py-0.5 text-foreground"}>{part}</span>
                    {/each}
                  </div>
                </div>
              </label>
            {/each}
          </RadioGroup.Root>
        </Tabs.Content>

        <Tabs.Content value="camera" class="space-y-6">
          <section>
            {@render heading("Bluetooth", "Offload finds and pairs with your camera over Bluetooth, then copies over the camera's Wi-Fi.")}
            <div class="flex items-center justify-between gap-3 rounded-xl border bg-card p-3.5">
              <div class="flex items-center gap-3">
                <span class="grid size-9 place-items-center rounded-lg bg-primary/10 text-primary"><Bluetooth class="size-4" /></span>
                <Badge variant={bt.tone}>{bt.label}</Badge>
              </div>
              {#if permission !== "granted"}
                <Button size="sm" variant="outline" onclick={openBluetoothSettings} disabled={!inTauri}>Open Bluetooth settings</Button>
              {/if}
            </div>
          </section>

          <section>
            {@render heading("Cameras", "DJI Osmo cameras. Untested models use the same protocol; tell us how yours goes.")}
            <div class="divide-y overflow-hidden rounded-xl border bg-card">
              {#each CAMERAS as group (group.family)}
                <div class="flex items-start gap-3 px-3.5 py-3">
                  <span class="w-24 shrink-0 text-[12px] font-medium">{group.family}</span>
                  <div class="flex flex-wrap gap-1.5">
                    {#each group.models as [name, tested] (name)}
                      <span class="inline-flex items-center gap-1 rounded-md border px-2 py-0.5 text-[11.5px]">
                        {name}
                        {#if tested}<Check class="size-3 text-emerald-600 dark:text-emerald-400" aria-label="tested" />{/if}
                      </span>
                    {/each}
                  </div>
                </div>
              {/each}
            </div>
            <p class="mt-2 flex items-center gap-1.5 text-[11.5px] text-muted-foreground">
              <Check class="size-3 text-emerald-600 dark:text-emerald-400" /> Tested end to end. GoPro is planned; other brands aren't supported yet.
            </p>
          </section>
        </Tabs.Content>

        <Tabs.Content value="about" class="space-y-4">
          <div class="flex items-center gap-3.5 rounded-xl border bg-card p-4">
            <span class="grid size-11 shrink-0 place-items-center rounded-xl bg-foreground"><span class="size-3 rounded-full bg-rec"></span></span>
            <div class="min-w-0 flex-1">
              <div class="text-[15px] font-semibold">Offload <span class="font-mono text-[12px] font-normal text-muted-foreground">{version}</span></div>
              <p class="text-[12px] text-muted-foreground">Copies footage from your camera to this computer. Copy only: clips on the camera are never changed.</p>
            </div>
          </div>
          <div class="flex flex-wrap gap-2">
            <Button size="sm" variant="outline" onclick={checkUpdates} disabled={checkingUpdate || !inTauri}>
              <RefreshCw class={checkingUpdate ? "animate-spin" : ""} />{checkingUpdate ? "Checking…" : "Check for updates"}
            </Button>
            <Button size="sm" variant="outline" onclick={onOpenFeedback}><MessageSquare />Send feedback</Button>
          </div>
          {#if !inTauri}
            <p class="flex items-center gap-1.5 text-[11.5px] text-muted-foreground"><TriangleAlert class="size-3.5" />Updates and Bluetooth only work inside the app.</p>
          {/if}
        </Tabs.Content>
      </div>

      <div class="flex justify-end border-t bg-muted/30 px-6 py-3">
        <Button size="sm" onclick={onClose}>Done</Button>
      </div>
    </Tabs.Root>
  </Dialog.Content>
</Dialog.Root>
