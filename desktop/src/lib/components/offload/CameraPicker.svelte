<script>
  import { bluetoothHint } from "$lib/platform.js";
  import Bluetooth from "@lucide/svelte/icons/bluetooth";
  import Camera from "@lucide/svelte/icons/camera";
  import ChevronRight from "@lucide/svelte/icons/chevron-right";
  import Loader from "@lucide/svelte/icons/loader-circle";
  import ShieldCheck from "@lucide/svelte/icons/shield-check";
  import BluetoothOff from "@lucide/svelte/icons/bluetooth-off";
  import SearchX from "@lucide/svelte/icons/search-x";
  import { fly, fade } from "svelte/transition";
  import { flip } from "svelte/animate";
  import { ms, rise, settle, DURATION } from "$lib/motion.js";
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
      // A scan that failed never looked, so it found nothing to report: show
      // the reason alone, not also "no camera yet, turn it on", which sends
      // the person to a camera that was never the problem.
      cameras = res.error && !res.cameras?.length ? null : res.cameras;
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

  // "Bluetooth is off" is a state to fix, not a failure: it gets a calm
  // callout with the way out, instead of red text.
  const radioOff = $derived(!!error && /Bluetooth is off/.test(error));
  const radioOffHint = $derived(error?.replace(/^Bluetooth is off\.?\s*/, "") || "Turn it on, then search again.");

  const steps = [
    ["Pair", "Approve once on the camera's screen."],
    ["Join", "This computer joins the camera's Wi-Fi."],
    ["Copy", "New clips land in your save folder, full quality."],
  ];
</script>

<div class="space-y-5">
  <section class="pb-2 pt-4 text-center">
    <div class="rise-in roomy-only relative mx-auto mb-5 flex size-16 items-center justify-center">
      {#if scanning}
        <span class="absolute inset-0 animate-pulse-ring rounded-full bg-white/40 dark:bg-white/15"></span>
        <span class="absolute inset-0 animate-pulse-ring rounded-full bg-white/40 [animation-delay:0.8s] dark:bg-white/15"></span>
      {/if}
      <span class={["relative flex size-16 items-center justify-center rounded-2xl bg-white text-neutral-900 shadow-[0_12px_30px_-12px_rgb(120_20_10/0.45)] dark:bg-neutral-900 dark:text-white", scanning && "animate-breathe"]}>
        <Camera class="size-7" />
      </span>
    </div>
    <h1 class="rise-in text-balance text-[34px] font-[650] leading-[1.06] tracking-[-0.03em] text-white [text-shadow:0_2px_30px_rgb(120_20_10/0.2)] [animation-delay:60ms] sm:text-display">
      Bring your footage home
    </h1>
    <p class="rise-in tall-only mx-auto mt-3 max-w-[30rem] text-pretty text-lede text-white/85 [animation-delay:120ms]">
      Switch on your camera and keep it close. Clips copy straight to this computer over the camera's own Wi-Fi: no
      cable, no phone, no cloud.
    </p>
    <div class="rise-in mt-6 flex justify-center [animation-delay:180ms]">
      <Button size="lg" variant="secondary" class="press min-w-44" onclick={scan} disabled={busy || scanning} aria-describedby="scan-status">
        {#if scanning}<Loader class="animate-spin" />{:else}<Bluetooth />{/if}
        {scanning ? "Searching…" : cameras ? "Search again" : "Find my camera"}
      </Button>
    </div>
    <!-- The trust line belongs where people decide to start, not in the footer. -->
    <p class="rise-in mt-3 inline-flex items-center justify-center gap-1.5 text-[12.5px] text-white/80 [animation-delay:240ms]">
      <ShieldCheck class="size-3.5 shrink-0" aria-hidden="true" />
      Copy only: nothing on the camera is changed or deleted.
    </p>
    <span id="scan-status" class="sr-only" aria-live="polite">
      {scanning ? "Searching for cameras nearby" : cameras ? `${cameras.length} camera${cameras.length === 1 ? "" : "s"} found` : ""}
    </span>
  </section>

  {#if blocked}
    <div class="flex flex-wrap items-center gap-3 rounded-xl border border-amber-200 bg-amber-50 p-4 text-help text-amber-900 dark:border-amber-500/20 dark:bg-amber-500/5 dark:text-amber-200" role="alert" in:fly={rise()}>
      <span class="min-w-0 flex-1">
        <strong class="font-semibold">Offload needs Bluetooth.</strong>
        {permission === "restricted"
          ? "Bluetooth is blocked on this computer by a device policy."
          : bluetoothHint}
      </span>
      {#if permission === "denied"}<Button size="sm" variant="outline" class="press" onclick={openSettings}>Open Bluetooth settings</Button>{/if}
    </div>
  {:else if permission === "not_determined"}
    <p class="text-center text-help text-muted-foreground">
      The first search asks to let Offload use Bluetooth; click <strong class="font-medium text-foreground">Allow</strong>. Connecting
      also asks for Local Network, so it can reach the camera's Wi-Fi.
    </p>
  {:else if permission === "unavailable" && capabilities?.bluetooth_reason}
    <div class="rounded-xl border border-amber-200 bg-amber-50 p-4 text-help text-amber-900 dark:border-amber-500/20 dark:bg-amber-500/5 dark:text-amber-200">
      <strong class="font-semibold">{capabilities.bluetooth_unknown ? "Bluetooth status unknown." : "Bluetooth is off."}</strong> {capabilities.bluetooth_reason}
    </div>
  {/if}

  {#if radioOff && !blocked}
    <div class="flex items-center gap-3 rounded-xl bg-card p-4" role="alert" in:fly={rise()}>
      <span class="flex size-9 shrink-0 items-center justify-center rounded-xl bg-amber-100 text-amber-700 dark:bg-amber-500/15 dark:text-amber-300">
        <BluetoothOff class="size-[18px]" />
      </span>
      <div class="min-w-0 flex-1">
        <div class="text-title font-medium">Bluetooth is off</div>
        <div class="text-help text-muted-foreground">{radioOffHint}</div>
      </div>
      <Button size="sm" variant="outline" class="press" onclick={openSettings}>Open Bluetooth settings</Button>
    </div>
  {:else if error && !blocked}
    <div class="flex flex-wrap items-center justify-center gap-3 text-center text-help text-rec" role="alert" in:fade={{ duration: ms(DURATION.quick) }}>
      <span>{error}</span>
      {#if /Privacy/.test(error)}<Button size="sm" variant="outline" class="press" onclick={openSettings}>Open Bluetooth settings</Button>{/if}
    </div>
  {/if}

  {#if cameras || scanning}
    <div class="overflow-hidden rounded-xl bg-card" in:fly={{ y: 10, duration: ms(DURATION.slow), easing: settle }}>
      <div class="flex items-center justify-between border-b px-4 py-2.5">
        <span class="text-label font-medium uppercase tracking-[0.06em] text-muted-foreground">Nearby</span>
        <span class="text-label tabular-nums text-muted-foreground">
          {#if scanning}Searching…{:else}{cameras.length} camera{cameras.length === 1 ? "" : "s"} found{/if}
        </span>
      </div>
      {#if scanning && !cameras?.length}
        <!-- Placeholder rows while the first search runs: the card holds its
             shape, so results slide into place instead of the page jumping. -->
        {#each [0, 1] as n (n)}
          <div class="flex items-center gap-3 border-b px-4 py-3 last:border-b-0" aria-hidden="true">
            <span class="size-9 shrink-0 rounded-xl bg-muted"></span>
            <div class="flex-1 space-y-2">
              <div class="relative h-3 w-40 overflow-hidden rounded-full bg-muted">
                <span class="absolute inset-0 animate-shimmer bg-gradient-to-r from-transparent via-foreground/[0.06] to-transparent" style="animation-delay: {n * 120}ms"></span>
              </div>
              <div class="relative h-2.5 w-24 overflow-hidden rounded-full bg-muted">
                <span class="absolute inset-0 animate-shimmer bg-gradient-to-r from-transparent via-foreground/[0.06] to-transparent" style="animation-delay: {n * 120 + 60}ms"></span>
              </div>
            </div>
          </div>
        {/each}
      {:else if cameras.length === 0}
        <div class="px-6 py-7 text-center" in:fade={{ duration: ms(DURATION.base) }}>
          <span class="mx-auto flex size-10 items-center justify-center rounded-xl bg-muted text-muted-foreground">
            <SearchX class="size-5" />
          </span>
          <div class="mt-3 text-title font-medium">No camera found</div>
          <ul class="mx-auto mt-1.5 max-w-sm space-y-0.5 text-help text-muted-foreground">
            <li>Turn the camera on and wake its screen.</li>
            <li>Keep it within a metre or two of this computer.</li>
            <li>Close DJI Mimo on your phone, then search again.</li>
          </ul>
          {#if direct?.length}
            <p class="tall-only mx-auto mt-4 max-w-md text-pretty text-label leading-relaxed text-muted-foreground/80">
              Offload copies straight from {direct.join(", ")}. Other cameras will come in through your phone once that's in the app.
            </p>
          {/if}
        </div>
      {:else}
        {#each cameras as cam, i (cam.id)}
          <div class="tap-row lean-row flex items-center gap-3 border-b px-4 py-3 transition-colors duration-150 last:border-b-0 hover:bg-muted/40" in:fly={rise(i)} animate:flip={{ duration: ms(DURATION.base), easing: settle }}>
            <span class="flex size-9 shrink-0 items-center justify-center rounded-xl bg-background">
              <Camera class="size-[18px]" />
            </span>
            <div class="min-w-0 flex-1">
              <div class="flex items-center gap-2">
                <span class="truncate text-title font-medium">{cam.model || cam.name}</span>
                {#if cam.supported}
                  {#if cam.verified}<Badge variant="success">Tested</Badge>{:else}<Badge variant="warning">Untested</Badge>{/if}
                {:else if cam.route === "phone"}<Badge variant="warning">Phone route · soon</Badge>
                {:else}<Badge variant="destructive">Not supported</Badge>{/if}
              </div>
              <!-- A camera Offload can't read straight from says why, rather than
                   leaving the person to guess what "not supported" means. -->
              <div class="mt-0.5 truncate text-label text-muted-foreground" title={cam.reason || cam.name}>{cam.reason || cam.name}</div>
            </div>
            <SignalBars level={signal(cam.rssi)} />
            <Button size="sm" variant={cam.supported ? "default" : "outline"} class="press" onclick={() => onConnect(cam)} disabled={busy || !cam.supported}>
              Connect <ChevronRight class="lean" />
            </Button>
          </div>
        {/each}
      {/if}
    </div>
  {/if}

  <div class="rise-in [animation-delay:300ms]">
    <SaveFolder disabled={busy} />
  </div>

  {#if !copiedBefore}
  <div class="tall-only grid gap-3 sm:grid-cols-3">
    {#each steps as [title, text], i (title)}
      <div class="rise-in rounded-xl bg-card p-5" style="animation-delay: {360 + i * 60}ms">
        <div class="flex items-center gap-2">
          <span class="flex size-5 items-center justify-center rounded-full bg-primary text-[11px] font-semibold tabular-nums text-primary-foreground">{i + 1}</span>
          <span class="text-title font-medium">{title}</span>
        </div>
        <p class="mt-1.5 text-help text-muted-foreground">{text}</p>
      </div>
    {/each}
  </div>
  {/if}
</div>
