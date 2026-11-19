<script>
  import { bluetoothHint } from "$lib/platform.js";
  import Bluetooth from "@lucide/svelte/icons/bluetooth";
  import Camera from "@lucide/svelte/icons/camera";
  import ChevronRight from "@lucide/svelte/icons/chevron-right";
  import Loader from "@lucide/svelte/icons/loader-circle";
  import Power from "@lucide/svelte/icons/power";
  import { Button } from "$lib/components/ui/button/index.js";
  import { Badge } from "$lib/components/ui/badge/index.js";
  import { Switch } from "$lib/components/ui/switch/index.js";
  import { api } from "$lib/native.js";
  import { signal } from "$lib/format.js";
  import SignalBars from "./SignalBars.svelte";
  import SaveFolder from "./SaveFolder.svelte";

  /** Home screen: find cameras over Bluetooth, pick one, see where files go. */
  let { capabilities = null, onConnect, onScanned = () => {}, busy = false } = $props();
  const permission = $derived(capabilities?.bluetooth_permission);
  const blocked = $derived(permission === "denied" || permission === "restricted");

  let autoPowerOff = $state(true);
  let clientName = $state("Dhix");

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

  async function scan() {
    scanning = true;
    error = null;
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
    <div class="mb-3 inline-flex items-center gap-1.5 rounded-full border border-white/20 bg-white/10 px-3 py-1 text-[12px] font-medium text-white backdrop-blur">
      <span class="size-1.5 rounded-full bg-emerald-400 animate-pulse"></span>
      <span>Offload v2.0 · Auto-Offload & Expanded Model Architecture</span>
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
      <strong class="font-semibold">Bluetooth is off.</strong> {capabilities.bluetooth_reason}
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
        </div>
      {/if}
      {#each cameras as cam (cam.id)}
        <div class="flex items-center gap-3 px-4 py-3">
          <span class="flex size-9 shrink-0 items-center justify-center rounded-xl bg-background">
            <Camera class="size-[18px]" />
          </span>
          <div class="min-w-0 flex-1">
            <div class="flex items-center gap-2">
              <span class="truncate text-sm font-medium">{cam.model || cam.name}</span>
              {#if !cam.supported}<Badge variant="destructive">Not supported</Badge>
              {:else if cam.verified}<Badge variant="success">Tested</Badge>
              {:else}<Badge variant="warning">Untested</Badge>{/if}
            </div>
            <div class="mt-0.5 truncate text-[12px] text-muted-foreground">{cam.name}</div>
          </div>
          <SignalBars level={signal(cam.rssi)} />
          <Button size="sm" variant={cam.supported ? "default" : "outline"} onclick={() => onConnect(cam)} disabled={busy || !cam.supported}>
            Connect <ChevronRight />
          </Button>
        </div>
      {/each}
    </div>
  {/if}

  <div class="rounded-xl border bg-card p-4">
    <div class="flex items-start gap-3">
      <span class="grid size-9 shrink-0 place-items-center rounded-xl bg-background text-primary">
        <Power class="size-[18px]" />
      </span>
      <div class="min-w-0 flex-1">
        <div class="flex items-center justify-between gap-2">
          <div class="flex items-center gap-2">
            <span class="text-[14px] font-semibold">Offload after power off</span>
            <Badge variant="outline" class="text-[11px]">DJI Osmo Pocket & Action</Badge>
          </div>
          <Switch checked={autoPowerOff} onCheckedChange={(v) => (autoPowerOff = v)} aria-label="Auto-offload after power off" />
        </div>
        <p class="mt-1 text-[13px] text-muted-foreground">
          Files will be automatically transferred to <strong class="text-foreground">{clientName}</strong> after power off. Uses a small amount of battery.
        </p>
      </div>
    </div>
  </div>

  <SaveFolder disabled={busy} />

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
</div>
