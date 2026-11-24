<script>
  import { bluetoothHint } from "$lib/platform.js";
  import Bluetooth from "@lucide/svelte/icons/bluetooth";
  import Camera from "@lucide/svelte/icons/camera";
  import ChevronRight from "@lucide/svelte/icons/chevron-right";
  import Loader from "@lucide/svelte/icons/loader-circle";
  import ShieldCheck from "@lucide/svelte/icons/shield-check";
  import { Button } from "$lib/components/ui/button/index.js";
  import { Badge } from "$lib/components/ui/badge/index.js";
  import { api, inTauri } from "$lib/native.js";
  import { signal } from "$lib/format.js";
  import SignalBars from "./SignalBars.svelte";
  import SaveFolder from "./SaveFolder.svelte";

  /** Home screen: find cameras over Bluetooth, pick one, see where files go. */
  let { capabilities = null, onConnect, onScanned = () => {}, busy = false } = $props();
  const permission = $derived(capabilities?.bluetooth_permission);
  const blocked = $derived(permission === "denied" || permission === "restricted");

  async function openSettings() {
    try {
      await api.openBluetoothSettings();
    } catch (e) {
      error = e.message;
    }
  }
  let scanning = $state(false);
  let cameras = $state(null);
  let error = $state(null);

  // Which bodies Offload reads straight from, for the "nothing found" case.
  // The engine owns the list (camera/support.rs), so this never goes stale.
  let direct = $state(null);
  async function loadCatalogue() {
    if (direct) return;
    try {
      const res = await api.supportedCameras();
      direct = res.cameras.filter((c) => c.route === "direct").map((c) => c.name);
    } catch {
      direct = [];
    }
  }

  async function scan() {
    if (scanning) return; // a held Return or a repeat must not start a second 6 s scan
    scanning = true;
    error = null;
    loadCatalogue();
    try {
      const res = await api.scan();
      cameras = res.cameras;
      if (res.error) error = res.error;
    } catch (e) {
      error = e.message;
    } finally {
      scanning = false;
      onScanned(); // the first search is when the system asks; pick up the answer
    }
  }

  // The three steps teach the first copy. Once anything has been copied
  // (the copy history knows), they're just in the way, so they go.
  let copiedBefore = $state(false);
  if (inTauri) {
    api
      .copyHistory()
      .then((h) => (copiedBefore = (h?.total?.files ?? 0) > 0))
      .catch(() => {});
  }

  const steps = [
    ["Pair", "Approve once on the camera's screen."],
    ["Join", "This computer joins the camera's Wi-Fi."],
    ["Copy", "New clips land in your save folder, full quality."],
  ];
</script>

<div class="space-y-5">
  <section class="pb-2 pt-4 text-center">
    <div class="roomy-only relative mx-auto mb-5 flex size-16 items-center justify-center">
      {#if scanning}
        <span class="absolute inset-0 animate-pulse-ring rounded-full bg-white/40 dark:bg-white/15"></span>
        <span class="absolute inset-0 animate-pulse-ring rounded-full bg-white/40 [animation-delay:0.8s] dark:bg-white/15"></span>
      {/if}
      <span class="relative flex size-16 items-center justify-center rounded-2xl bg-white text-neutral-900 shadow-[0_12px_30px_-12px_rgb(120_20_10/0.45)] dark:bg-neutral-900 dark:text-white">
        <Camera class="size-7" />
      </span>
    </div>
    <h1 class="text-balance text-[34px] font-bold leading-tight tracking-tight text-white [text-shadow:0_2px_30px_rgb(120_20_10/0.2)] sm:text-[44px]">
      Bring your footage home
    </h1>
    <p class="tall-only mx-auto mt-3 max-w-md text-pretty text-[16px] leading-relaxed text-white/85">
      Switch on your camera and keep it close. Clips copy straight to this computer over the camera's own Wi-Fi: no
      cable, no phone, no cloud.
    </p>
    <div class="mt-5 flex justify-center">
      <Button size="lg" variant="secondary" onclick={scan} disabled={busy || scanning}>
        {#if scanning}<Loader class="animate-spin" />{:else}<Bluetooth />{/if}
        {cameras ? "Search again" : "Find my camera"}
      </Button>
    </div>
    <!-- The trust line belongs where people decide to start, not in the footer. -->
    <p class="mt-3 inline-flex items-center justify-center gap-1.5 text-[12.5px] text-white/85">
      <ShieldCheck class="size-3.5 shrink-0" aria-hidden="true" />
      Copy only: nothing on the camera is changed or deleted.
    </p>
  </section>

  {#if blocked}
    <div class="flex flex-wrap items-center gap-3 rounded-xl border border-amber-200 bg-amber-50 p-4 text-[13px] leading-relaxed text-amber-900 dark:border-amber-500/20 dark:bg-amber-500/5 dark:text-amber-200" role="alert">
      <span class="min-w-0 flex-1">
        <strong class="font-semibold">Offload needs Bluetooth.</strong>
        {permission === "restricted"
          ? "Bluetooth is blocked on this computer by a device policy."
          : bluetoothHint}
      </span>
      {#if permission === "denied"}<Button size="sm" variant="outline" onclick={openSettings}>Open Bluetooth settings</Button>{/if}
    </div>
  {:else if permission === "not_determined"}
    <p class="text-center text-[13px] text-muted-foreground">
      The first search asks to let Offload use Bluetooth; click <strong class="font-medium text-foreground">Allow</strong>. Connecting
      also asks for Local Network, so it can reach the camera's Wi-Fi.
    </p>
  {:else if permission === "unavailable" && capabilities?.bluetooth_reason}
    <div class="rounded-xl border border-amber-200 bg-amber-50 p-4 text-[13px] leading-relaxed text-amber-900 dark:border-amber-500/20 dark:bg-amber-500/5 dark:text-amber-200">
      <strong class="font-semibold">{capabilities.bluetooth_unknown ? "Bluetooth status unknown." : "Bluetooth is off."}</strong> {capabilities.bluetooth_reason}
    </div>
  {/if}

  {#if error && !blocked}
    <div class="flex flex-wrap items-center justify-center gap-3 text-center text-[13px] text-rec" role="alert">
      <span>{error}</span>
      {#if /Bluetooth is off|Privacy/.test(error)}<Button size="sm" variant="outline" onclick={openSettings}>Open Bluetooth settings</Button>{/if}
    </div>
  {/if}

  {#if cameras}
    <div class="divide-y overflow-hidden rounded-xl bg-card">
      <div class="flex items-center justify-between px-4 py-2.5">
        <span class="text-[12px] font-medium uppercase tracking-wide text-muted-foreground">Nearby</span>
        <span class="text-[12px] text-muted-foreground">
          {cameras.length} camera{cameras.length === 1 ? "" : "s"} found
        </span>
      </div>
      {#if cameras.length === 0}
        <div class="px-4 py-6 text-center text-[13px] text-muted-foreground">
          No camera yet. Turn it on, wake the screen, and search again.
          {#if direct?.length}
            <div class="tall-only mx-auto mt-3 max-w-md text-pretty text-[12px] leading-relaxed">
              Offload copies straight from {direct.join(", ")}. Other cameras will come in through your phone once that's in the app.
            </div>
          {/if}
        </div>
      {/if}
      {#each cameras as cam (cam.id)}
        <div class="tap-row flex items-center gap-3 px-4 py-3">
          <span class="flex size-9 shrink-0 items-center justify-center rounded-xl bg-background">
            <Camera class="size-[18px]" />
          </span>
          <div class="min-w-0 flex-1">
            <div class="flex items-center gap-2">
              <span class="truncate text-sm font-medium">{cam.model || cam.name}</span>
              {#if cam.supported}
                {#if cam.verified}<Badge variant="success">Tested</Badge>{:else}<Badge variant="warning">Untested</Badge>{/if}
              {:else if cam.route === "phone"}<Badge variant="warning">Phone route · soon</Badge>
              {:else}<Badge variant="destructive">Not supported</Badge>{/if}
            </div>
            <!-- A camera Offload can't read straight from says why, rather than
                 leaving the person to guess what "not supported" means. -->
            <div class="mt-0.5 truncate text-[12px] text-muted-foreground" title={cam.reason || cam.name}>{cam.reason || cam.name}</div>
          </div>
          <SignalBars level={signal(cam.rssi)} />
          <Button size="sm" variant={cam.supported ? "default" : "outline"} onclick={() => onConnect(cam)} disabled={busy || !cam.supported}>
            Connect <ChevronRight />
          </Button>
        </div>
      {/each}
    </div>
  {/if}

  <SaveFolder disabled={busy} />

  {#if !copiedBefore}
  <div class="tall-only grid gap-3 sm:grid-cols-3">
    {#each steps as [title, text], i (title)}
      <div class="rounded-xl bg-card p-5">
        <div class="flex items-center gap-2">
          <span class="flex size-5 items-center justify-center rounded-full bg-primary text-[11px] font-semibold text-primary-foreground">{i + 1}</span>
          <span class="text-sm font-medium">{title}</span>
        </div>
        <p class="mt-1.5 text-[13px] leading-snug text-muted-foreground">{text}</p>
      </div>
    {/each}
  </div>
  {/if}
</div>
