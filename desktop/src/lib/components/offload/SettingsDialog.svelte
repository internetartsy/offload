<script>
  import { fileManager } from "$lib/platform.js";
  import Folder from "@lucide/svelte/icons/folder";
  import HardDrive from "@lucide/svelte/icons/hard-drive";
  import SlidersHorizontal from "@lucide/svelte/icons/sliders-horizontal";
  import Bluetooth from "@lucide/svelte/icons/bluetooth";
  import Cloud from "@lucide/svelte/icons/cloud";
  import Info from "@lucide/svelte/icons/info";
  import Check from "@lucide/svelte/icons/check";
  import Power from "@lucide/svelte/icons/power";
  import ExternalLink from "@lucide/svelte/icons/external-link";
  import MessageSquare from "@lucide/svelte/icons/message-square";
  import RefreshCw from "@lucide/svelte/icons/refresh-cw";
  import * as Dialog from "$lib/components/ui/dialog/index.js";
  import * as Tabs from "$lib/components/ui/tabs/index.js";
  import * as RadioGroup from "$lib/components/ui/radio-group/index.js";
  import { Button } from "$lib/components/ui/button/index.js";
  import { Badge } from "$lib/components/ui/badge/index.js";
  import { api, freeSpace, inTauri } from "$lib/native.js";
  import { bytes } from "$lib/format.js";
  import { toast } from "svelte-sonner";
  import { checkForUpdate } from "$lib/updates.js";

  /**
   * Central settings dialog: storage destination, sorting rules,
   * Bluetooth permission, and about / updates.
   */
  let { onClose, version = "2.0.0", capabilities = null, onOpenFeedback = () => {} } = $props();

  let open = $state(true);
  let activeTab = $state("storage");
  let places = $state(null);
  let freeBytes = $state(null);
  let busy = $state(false);
  let checkingUpdate = $state(false);

  const permission = $derived(capabilities?.bluetooth_permission || "unknown");
  const PERMISSION_LABEL = { granted: "Allowed", denied: "Not allowed", restricted: "Restricted", not_determined: "Not asked yet", unavailable: "Unavailable", unknown: "Unknown" };

  async function loadSettings() {
    try {
      const p = await api.settings();
      places = p;
      if (p?.destination) {
        try {
          freeBytes = await freeSpace(p.destination);
        } catch {
          freeBytes = null;
        }
      }
    } catch (e) {
      toast.error(e.message);
    }
  }

  loadSettings();

  async function chooseOther() {
    busy = true;
    try {
      const next = await api.chooseDestination();
      if (!next.cancelled && next.destination) {
        places = next;
        try {
          freeBytes = await freeSpace(next.destination);
        } catch {
          freeBytes = null;
        }
        toast.success(`Save folder updated`);
      }
    } catch (e) {
      toast.error(e.message);
    } finally {
      busy = false;
    }
  }

  async function setDestination(path) {
    busy = true;
    try {
      const next = await api.setDestination(path);
      if (next?.destination) {
        places = next;
        try {
          freeBytes = await freeSpace(next.destination);
        } catch {
          freeBytes = null;
        }
        toast.success(`Save folder updated`);
      }
    } catch (e) {
      toast.error(e.message);
    } finally {
      busy = false;
    }
  }

  async function setSortMode(mode) {
    try {
      places = await api.setSortMode(mode);
      toast.success("Folder layout updated");
    } catch (e) {
      toast.error(e.message);
    }
  }

  async function revealDestination() {
    try {
      await api.reveal();
    } catch (e) {
      toast.error(e.message);
    }
  }

  async function chooseSecondary() {
    busy = true;
    try {
      const next = await api.chooseSecondaryDestination();
      if (!next.cancelled) {
        places = next;
        toast.success("Secondary backup drive enabled");
      }
    } catch (e) {
      toast.error(e.message);
    } finally {
      busy = false;
    }
  }

  async function clearSecondary() {
    busy = true;
    try {
      const next = await api.setSecondaryDestination(null);
      places = next;
      toast.info("Secondary backup drive disabled");
    } catch (e) {
      toast.error(e.message);
    } finally {
      busy = false;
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
      if (update) {
        toast.info(`Version ${update.version} is available!`);
      } else {
        toast.success(`Offload ${version} is up to date.`);
      }
    } catch {
      toast.error("Couldn't check for updates. Check internet connection.");
    } finally {
      checkingUpdate = false;
    }
  }

  const LAYOUTS = [
    {
      id: "by_quality",
      title: "By quality",
      desc: "4K 60fps Landscape, 1080p 30fps Portrait, Photos\u2026",
      example: "Offload / 4K 60fps Landscape / DJI_0001.MP4",
    },
    {
      id: "by_date",
      title: "By date",
      desc: "2026-11-20 \u2014 one folder per shoot day",
      example: "Offload / 2026-11-20 / DJI_0001.MP4",
    },
    {
      id: "by_date_and_quality",
      title: "By date, then quality",
      desc: "Shoot day sub-categorized by recording quality",
      example: "Offload / 2026-11-20 / 4K 60fps / DJI_0001.MP4",
    },
    {
      id: "flat",
      title: "No folders (Flat)",
      desc: "Every clip copied straight into the destination folder",
      example: "Offload / DJI_0001.MP4",
    },
  ];
</script>

<Dialog.Root bind:open onOpenChange={(o) => !o && onClose()}>
  <Dialog.Content class="sm:max-w-[560px] p-0 overflow-hidden rounded-2xl gap-0 max-h-[85vh] flex flex-col bg-background border shadow-2xl">
    <Dialog.Header class="px-6 pt-5 pb-3 border-b bg-muted/30">
      <div class="flex items-center gap-2">
        <span class="size-2 rounded-full bg-primary"></span>
        <Dialog.Title class="text-[17px] font-semibold tracking-tight">Settings</Dialog.Title>
        <span class="rounded-full bg-primary/10 px-2 py-0.5 text-[10px] font-mono font-medium text-primary border border-primary/20">v{version}</span>
      </div>
      <Dialog.Description class="text-[12.5px] text-muted-foreground">
        Save folder, folder layout, Bluetooth and updates.
      </Dialog.Description>
    </Dialog.Header>

    <Tabs.Root bind:value={activeTab} class="flex-1 flex flex-col min-h-0">
      <div class="px-6 pt-3 pb-2 border-b bg-muted/15">
        <Tabs.List class="grid grid-cols-4 w-full h-9">
          <Tabs.Trigger value="storage" class="text-[12px] gap-1.5">
            <Folder class="size-3.5" /> Storage
          </Tabs.Trigger>
          <Tabs.Trigger value="organization" class="text-[12px] gap-1.5">
            <SlidersHorizontal class="size-3.5" /> Layout
          </Tabs.Trigger>
          <Tabs.Trigger value="camera" class="text-[12px] gap-1.5">
            <Power class="size-3.5" /> Camera
          </Tabs.Trigger>
          <Tabs.Trigger value="about" class="text-[12px] gap-1.5">
            <Info class="size-3.5" /> About
          </Tabs.Trigger>
        </Tabs.List>
      </div>

      <div class="flex-1 overflow-y-auto px-6 py-4 space-y-4">
        {#if activeTab === "storage"}
          <div class="space-y-4">
            <div>
              <div class="text-[13px] font-medium mb-1.5 flex items-center justify-between">
                <span>Save Destination</span>
                {#if freeBytes != null}
                  <span class="text-[11.5px] font-normal text-muted-foreground">
                    Free on disk: <strong class="text-foreground font-mono">{bytes(freeBytes)}</strong>
                  </span>
                {/if}
              </div>
              <div class="rounded-xl border bg-card p-3.5 space-y-3">
                <div class="flex items-center gap-3">
                  <span class="grid size-9 shrink-0 place-items-center rounded-lg bg-primary/10 text-primary">
                    <Folder class="size-4" />
                  </span>
                  <div class="min-w-0 flex-1">
                    <div class="text-[13px] font-mono truncate" title={places?.destination || ""}>
                      {places?.display || places?.destination || "~/Movies/Offload"}
                    </div>
                  </div>
                </div>

                <div class="flex items-center gap-2 pt-1 border-t">
                  <Button size="sm" variant="default" onclick={chooseOther} disabled={busy}>
                    Choose another folder…
                  </Button>
                  <Button size="sm" variant="outline" onclick={revealDestination}>
                    Show in {fileManager}
                  </Button>
                  {#if places && places.destination !== places.default}
                    <Button size="sm" variant="ghost" onclick={() => setDestination(places.default)} disabled={busy}>
                      Reset to default
                    </Button>
                  {/if}
                </div>
              </div>
            </div>

            <div>
              <div class="text-[13px] font-medium mb-1.5 flex items-center justify-between">
                <span>Secondary Backup Target (Shuttle SSD / Mirror)</span>
                {#if places?.secondary_destination}
                  <Badge variant="success" class="text-[10px]">Dual Ingest Active</Badge>
                {:else}
                  <Badge variant="outline" class="text-[10px]">Optional</Badge>
                {/if}
              </div>
              <div class="rounded-xl border bg-card p-3.5 space-y-3">
                {#if places?.secondary_destination}
                  <div class="flex items-center gap-3">
                    <span class="grid size-9 shrink-0 place-items-center rounded-lg bg-emerald-500/10 text-emerald-600 dark:text-emerald-400">
                      <HardDrive class="size-4" />
                    </span>
                    <div class="min-w-0 flex-1">
                      <div class="text-[13px] font-mono truncate" title={places.secondary_destination}>
                        {places.secondary_display || places.secondary_destination}
                      </div>
                      <div class="text-[11.5px] text-muted-foreground mt-0.5">Clips mirror here simultaneously in a single read pass</div>
                    </div>
                  </div>
                  <div class="flex items-center gap-2 pt-1 border-t">
                    <Button size="sm" variant="outline" onclick={chooseSecondary} disabled={busy}>
                      Change Backup Drive…
                    </Button>
                    <Button size="sm" variant="ghost" onclick={clearSecondary} disabled={busy} class="text-rec hover:text-rec">
                      Remove
                    </Button>
                  </div>
                {:else}
                  <div class="flex items-start gap-3">
                    <span class="grid size-9 shrink-0 place-items-center rounded-lg bg-muted text-muted-foreground">
                      <HardDrive class="size-4" />
                    </span>
                    <div class="min-w-0 flex-1">
                      <div class="text-[13px] font-medium">Dual-Target Ingestion</div>
                      <p class="text-[12px] text-muted-foreground mt-0.5">
                        Mirror footage to a second portable SSD or RAID during transfer with zero camera battery loss.
                      </p>
                    </div>
                  </div>
                  <div class="pt-1 border-t">
                    <Button size="sm" variant="secondary" onclick={chooseSecondary} disabled={busy}>
                      Select Backup / Shuttle SSD…
                    </Button>
                  </div>
                {/if}
              </div>
            </div>

            {#if places?.recent?.length > 1}
              <div>
                <div class="text-[12px] font-medium uppercase tracking-wide text-muted-foreground mb-2">Recent Save Folders</div>
                <div class="divide-y rounded-xl border bg-card overflow-hidden">
                  {#each places.recent as r (r.path)}
                    <button
                      class="flex w-full items-center justify-between gap-3 px-3.5 py-2.5 text-left text-[13px] hover:bg-muted/50 transition-colors"
                      onclick={() => setDestination(r.path)}
                      disabled={busy}
                    >
                      <span class="flex items-center gap-2.5 min-w-0">
                        <span class="size-4 shrink-0 flex items-center justify-center">
                          {#if r.path === places.destination}
                            <Check class="size-4 text-primary" />
                          {/if}
                        </span>
                        <span class="font-mono text-[12.5px] truncate" title={r.path}>{r.display}</span>
                      </span>
                      {#if r.path === places.default}
                        <Badge variant="outline" class="text-[10px] shrink-0">Default</Badge>
                      {/if}
                    </button>
                  {/each}
                </div>
              </div>
            {/if}
          </div>

        {:else if activeTab === "organization"}
          <div class="space-y-4">
            <div>
              <div class="text-[13px] font-medium mb-1">Folder Structure</div>
              <p class="text-[12px] text-muted-foreground mb-3">
                Choose how files are organized on disk when imported from your camera.
              </p>
              <RadioGroup.Root value={places?.sort_mode || "by_quality"} onValueChange={(m) => setSortMode(m)} class="gap-2.5">
                {#each LAYOUTS as item (item.id)}
                  <label
                    class={[
                      "flex cursor-pointer items-start gap-3 rounded-xl border p-3.5 transition-colors",
                      places?.sort_mode === item.id ? "border-primary bg-primary/5" : "hover:bg-muted/40",
                    ]}
                  >
                    <RadioGroup.Item value={item.id} id={item.id} class="mt-0.5" />
                    <div class="min-w-0 flex-1">
                      <div class="flex items-center gap-2">
                        <span class="text-[13.5px] font-medium">{item.title}</span>
                        {#if item.id === "by_quality"}
                          <Badge variant="outline" class="text-[10px]">Default</Badge>
                        {/if}
                      </div>
                      <p class="text-[12px] text-muted-foreground mt-0.5">{item.desc}</p>
                      <p class="font-mono text-[11px] text-muted-foreground/80 mt-1.5 bg-muted/50 px-2 py-0.5 rounded w-fit">
                        {item.example}
                      </p>
                    </div>
                  </label>
                {/each}
              </RadioGroup.Root>
            </div>
          </div>

        {:else if activeTab === "camera"}
          <div class="space-y-4">
            <div class="rounded-xl border bg-card p-4 space-y-3">
              <div class="flex items-start justify-between gap-3">
                <div class="flex items-start gap-3">
                  <span class="grid size-9 shrink-0 place-items-center rounded-xl bg-primary/10 text-primary">
                    <Power class="size-4" />
                  </span>
                  <div>
                    <div class="flex items-center gap-2">
                      <span class="text-[13.5px] font-semibold">Offload after power off</span>
                      <Badge variant="outline" class="text-[10px]">DJI, HoverAir & Feiyu</Badge>
                    </div>
                    <p class="text-[12px] text-muted-foreground mt-1">
                      Automatically start footage transfer when camera is powered down nearby (uses minimal battery).
                    </p>
                  </div>
                </div>
                <Switch checked={autoPowerOff} onCheckedChange={(v) => (autoPowerOff = v)} />
              </div>
            </div>

            <div class="rounded-xl border bg-card p-4 space-y-3">
              <div class="flex items-start gap-3">
                <span class="grid size-9 shrink-0 place-items-center rounded-xl bg-emerald-500/10 text-emerald-600 dark:text-emerald-400">
                  <ShieldCheck class="size-4" />
                </span>
                <div class="min-w-0 flex-1">
                  <div class="flex items-center gap-2">
                    <span class="text-[13.5px] font-semibold">DUML Battery Guard</span>
                    <Badge variant="success" class="text-[10px]">Active</Badge>
                  </div>
                  <p class="text-[12px] text-muted-foreground mt-1">
                    Monitors camera telemetry in real-time. Pauses high-speed ingest if battery drops below 20% to prevent corrupted clips.
                  </p>
                </div>
              </div>
            </div>

            <div class="rounded-xl border bg-card p-4 space-y-3">
              <div class="flex items-start justify-between gap-3">
                <div class="flex items-start gap-3">
                  <span class="grid size-9 shrink-0 place-items-center rounded-xl bg-blue-500/10 text-blue-600 dark:text-blue-400">
                    <Bluetooth class="size-4" />
                  </span>
                  <div>
                    <div class="flex items-center gap-2">
                      <span class="text-[13.5px] font-semibold">Bluetooth Status</span>
                      <Badge variant={permission === "granted" ? "success" : "warning"} class="text-[10px]">
                        {PERMISSION_LABEL[permission] || permission}
                      </Badge>
                    </div>
                    <p class="text-[12px] text-muted-foreground mt-1">
                      Required for camera beacon discovery and automatic Wi-Fi handshake.
                    </p>
                  </div>
                </div>
                {#if permission !== "granted"}
                  <Button size="sm" variant="outline" onclick={openBluetoothSettings}>
                    Open Settings
                  </Button>
                {/if}
              </div>
            </div>
          </div>

        {:else if activeTab === "about"}
          <div class="space-y-4">
            <div class="rounded-xl border bg-card p-5 text-center space-y-3">
              <div class="inline-flex size-12 items-center justify-center rounded-2xl bg-primary text-primary-foreground shadow-md">
                <span class="relative size-3 rounded-full bg-rec"></span>
              </div>
              <div>
                <h3 class="text-[16px] font-bold">Offload</h3>
                <p class="text-[12px] text-muted-foreground">High-Speed Camera Footage Ingestion Engine</p>
              </div>
              <div class="inline-flex items-center gap-1.5 rounded-full border bg-muted/60 px-3 py-0.5 text-[11px] font-mono text-muted-foreground">
                <span>Version {version}</span>
                <span>•</span>
                <span>Production</span>
              </div>
              <div class="pt-2 flex items-center justify-center gap-2">
                <Button size="sm" variant="secondary" onclick={checkUpdates} disabled={checkingUpdate || !inTauri}>
                  {#if checkingUpdate}
                    <RefreshCw class="size-3.5 animate-spin mr-1.5" /> Checking…
                  {:else}
                    <RefreshCw class="size-3.5 mr-1.5" /> Check for updates
                  {/if}
                </Button>
                <Button size="sm" variant="outline" onclick={onOpenFeedback} class="gap-1.5">
                  <MessageSquare class="size-3.5" /> Feedback
                </Button>
              </div>
            </div>

            <div class="rounded-xl border bg-card p-4 space-y-2 text-[12px] text-muted-foreground">
              <div class="font-medium text-foreground text-[12.5px]">Supported Hardware</div>
              <ul class="list-disc list-inside space-y-1">
                <li><strong>DJI:</strong> Osmo Pocket 3/4/4 Pro (QuickTransfer + Auto-Offload), Action 4/5 Pro/6, Nano</li>
                <li><strong>HoverAir:</strong> Versa (pocket camera with attachable wings / drone), X1 & X1 Pro</li>
                <li><strong>FeiyuTech:</strong> Feiyu Pocket 3 (modular detachable camera head), Pocket 2S</li>
                <li><strong>AgfaPhoto:</strong> Realishot series & Action Cam 4K</li>
                <li><strong>GoPro & Insta360:</strong> Open GoPro direct Wi-Fi & phone relay ingestion</li>
              </ul>
              <p class="pt-1 text-[11.5px]">Direct high-speed Wi-Fi ingestion and automatic clip organization.</p>
            </div>
          </div>
        {/if}
      </div>

      <div class="px-6 py-3 border-t bg-muted/30 flex items-center justify-between">
        <span class="text-[11px] text-muted-foreground font-mono">Preferences saved automatically</span>
        <Button size="sm" variant="default" onclick={onClose}>Done</Button>
      </div>
    </Tabs.Root>
  </Dialog.Content>
</Dialog.Root>