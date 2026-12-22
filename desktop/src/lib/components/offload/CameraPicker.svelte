<script>
  import { bluetoothHint } from "$lib/platform.js";
  import Camera from "@lucide/svelte/icons/camera";
  import FolderOpen from "@lucide/svelte/icons/folder-open";
  import ChevronRight from "@lucide/svelte/icons/chevron-right";
  import Loader from "@lucide/svelte/icons/loader-circle";
  import ShieldCheck from "@lucide/svelte/icons/shield-check";
  import BluetoothOff from "@lucide/svelte/icons/bluetooth-off";
  import SearchX from "@lucide/svelte/icons/search-x";
  import Wifi from "@lucide/svelte/icons/wifi";
  import { fly, fade } from "svelte/transition";
  import { flip } from "svelte/animate";
  import { ms, rise, settle, DURATION } from "$lib/motion.js";
  import { Button } from "$lib/components/ui/button/index.js";
  import { Badge } from "$lib/components/ui/badge/index.js";
  import { api, inTauri, followFindKey } from "$lib/native.js";
  import { signal } from "$lib/format.js";
  import SignalBars from "./SignalBars.svelte";
  import SdCard from "./SdCard.svelte";
  import SaveFolder from "./SaveFolder.svelte";
  // Bundled with the app, not fetched: the window has to look right offline.
  import vlogger from "../../../images/hero-vlogger.jpg";
  import sunrise from "../../../images/hero-sunrise.jpg";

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

  // Settings → General's key brings the window forward and looks right away;
  // the command palette's "Find my camera" does the same from inside.
  $effect(() => {
    const find = () => {
      if (!busy) scan();
    };
    const stop = followFindKey(find);
    window.addEventListener("offload:find-camera", find);
    return () => {
      window.removeEventListener("offload:find-camera", find);
      stop.then((f) => f());
    };
  });

  const STEPS = [
    { icon: Camera, title: "Pair", help: "Approve once on the camera's screen." },
    { icon: Wifi, title: "Join", help: "This computer joins the camera's Wi-Fi." },
    { icon: FolderOpen, title: "Copy", help: "New clips land in your save folder, full quality." },
  ];

  // First-time guidance stays out of the way once a copy has completed.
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

</script>

<div class="space-y-4">
  <section class="relative pb-1 pt-5 text-center sm:pt-9">
    <div class="hero-orbit pointer-events-none" aria-hidden="true"></div>
    <div class="hero-stills pointer-events-none" aria-hidden="true">
      <span class="hero-float hero-float-left"><Camera class="size-[22px]" /></span>
      <div class="hero-footage hero-footage-left">
        <img src={vlogger} alt="" />
        <span class="hero-footage-label">4K</span>
      </div>
      <div class="hero-footage hero-footage-right">
        <img src={sunrise} alt="" />
      </div>
      <span class="hero-float hero-float-right"><SdCard class="size-[22px]" /></span>
    </div>
    <div class="rise-in roomy-only relative mx-auto mb-4 flex size-14 items-center justify-center">
      {#if scanning}
        <span class="absolute inset-0 animate-pulse-ring rounded-full bg-white/40 dark:bg-white/15"></span>
        <span class="absolute inset-0 animate-pulse-ring rounded-full bg-white/40 [animation-delay:0.8s] dark:bg-white/15"></span>
      {/if}
      <span
        class={["relative size-14 rounded-[18px] bg-primary shadow-[0_12px_30px_-12px_rgb(120_20_10/0.45)]", scanning && "animate-breathe"]}
        role="img"
        aria-label="Offload"
      >
        <span class="absolute right-[18%] top-[18%] size-[30%] rounded-full bg-rec"></span>
      </span>
    </div>
    <h1 class="rise-in relative text-balance text-[32px] font-[650] leading-[1.06] tracking-[-0.03em] text-foreground [animation-delay:60ms] sm:text-[40px]">
      Bring your footage home
    </h1>
    <p class="rise-in tall-only relative mx-auto mt-2 max-w-[31rem] text-pretty text-[16px] leading-6 text-muted-foreground [animation-delay:120ms]">
      Switch on your camera and keep it close. Clips copy straight to this computer over the camera's own Wi-Fi: no
      cable, no phone, no cloud.
    </p>
    <div class="rise-in relative mt-5 flex justify-center [animation-delay:180ms]">
      <Button size="lg" data-guide="find-camera" class="press min-w-44 shadow-[0_12px_24px_-14px_rgb(0_0_0/0.8)]" onclick={scan} disabled={busy || scanning} aria-describedby="scan-status">
        {#if scanning}<Loader class="animate-spin" />{:else}<Wifi />{/if}
        {scanning ? "Searching…" : cameras ? "Search again" : "Find my camera"}
      </Button>
    </div>
    <!-- The trust line belongs where people decide to start, not in the footer. -->
    <p class="rise-in relative mt-3 inline-flex items-center justify-center gap-1.5 text-[12px] text-muted-foreground [animation-delay:240ms]">
      <ShieldCheck class="size-3.5 shrink-0" aria-hidden="true" />
      Copy only: nothing on the camera is changed or deleted.
    </p>
    <span id="scan-status" class="sr-only" aria-live="polite">
      {scanning ? "Searching for cameras nearby" : cameras ? `${cameras.length} camera${cameras.length === 1 ? "" : "s"} found` : ""}
    </span>
  </section>

  {#if !copiedBefore}
    <!-- Three steps on one strip. The number and the icon share a line and a
         hairline runs on to the next step, so it reads left to right as one
         journey rather than three boxes. -->
    <div
      class="rise-in tall-only mx-auto grid max-w-[46rem] grid-cols-[1fr_auto_1fr_auto_1fr] items-start rounded-[26px] bg-card/80 px-3 py-5 [animation-delay:280ms] sm:px-6"
      aria-label="Transfer steps: pair, join, then copy"
    >
      {#each STEPS as step, i (step.title)}
        {#if i > 0}
          <div class="mt-[18px] h-px w-3 bg-border sm:w-16" aria-hidden="true"></div>
        {/if}
        <div class="min-w-0 px-1 sm:px-3">
          <div class="mb-2.5 flex items-center gap-2 sm:gap-3">
            <span class="flex size-[22px] shrink-0 items-center justify-center rounded-full bg-primary text-[11px] font-semibold text-primary-foreground">{i + 1}</span>
            <step.icon class="size-[22px]" aria-hidden="true" />
          </div>
          <div class="text-title font-semibold">{step.title}</div>
          <p class="mt-1 text-[12px] leading-4 text-muted-foreground">{step.help}</p>
        </div>
      {/each}
    </div>
  {/if}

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
  {:else if error && !blocked && permission !== "unavailable"}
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
              Offload copies straight from {direct.join(", ")}.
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

  <div class="rise-in [animation-delay:280ms]">
    <SaveFolder disabled={busy} />
  </div>

</div>
