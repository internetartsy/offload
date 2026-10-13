<script>
  import Bluetooth from "@lucide/svelte/icons/bluetooth";
  import Camera from "@lucide/svelte/icons/camera";
  import ChevronRight from "@lucide/svelte/icons/chevron-right";
  import Loader from "@lucide/svelte/icons/loader-circle";
  import { Button } from "$lib/components/ui/button/index.js";
  import { Badge } from "$lib/components/ui/badge/index.js";
  import { api } from "$lib/native.js";
  import { signal } from "$lib/format.js";
  import SignalBars from "./SignalBars.svelte";
  import SaveFolder from "./SaveFolder.svelte";

  /** Home screen: find cameras over Bluetooth, pick one, see where files go. */
  let { capabilities = null, onConnect, busy = false } = $props();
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
    }
  }

  const steps = [
    ["Pair", "Approve once on the camera's screen."],
    ["Join", "This computer joins the camera's Wi-Fi."],
    ["Copy", "New clips land in your save folder, full quality."],
  ];
</script>

<div class="space-y-6">
  <section class="pb-4 pt-6 text-center">
    <div class="relative mx-auto mb-6 flex size-16 items-center justify-center">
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
    <p class="mx-auto mt-3 max-w-md text-pretty text-[16px] leading-relaxed text-white/85">
      Switch on your camera and keep it close. Clips copy straight to this computer over the camera's own Wi-Fi: no
      cable, no phone, no cloud.
    </p>
    <div class="mt-6 flex justify-center">
      <Button size="lg" variant="secondary" onclick={scan} disabled={busy || scanning}>
        {#if scanning}<Loader class="animate-spin" />{:else}<Bluetooth />{/if}
        {cameras ? "Search again" : "Find my camera"}
      </Button>
    </div>
  </section>

  {#if capabilities?.bluetooth === false}
    <div class="rounded-xl border border-amber-200 bg-amber-50 p-4 text-[13px] leading-relaxed text-amber-900 dark:border-amber-500/20 dark:bg-amber-500/5 dark:text-amber-200">
      <strong class="font-semibold">Bluetooth is off.</strong>
      {capabilities.bluetooth_reason || "Allow Offload in System Settings → Privacy & Security → Bluetooth, then search again."}
    </div>
  {/if}

  {#if error && capabilities?.bluetooth !== false}<p class="text-center text-[13px] text-rec" role="alert">{error}</p>{/if}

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
              {#if cam.demo}<Badge variant="info">Simulated</Badge>
              {:else if !cam.supported}<Badge variant="destructive">Not supported</Badge>
              {:else if cam.verified}<Badge variant="success">Tested</Badge>
              {:else}<Badge variant="warning">Untested</Badge>{/if}
            </div>
            <div class="mt-0.5 truncate text-[12px] text-muted-foreground">{cam.demo ? "Built-in stand-in for trying the flow" : cam.name}</div>
          </div>
          {#if !cam.demo}<SignalBars level={signal(cam.rssi)} />{/if}
          <Button size="sm" variant={cam.supported && !cam.demo ? "default" : "outline"} onclick={() => onConnect(cam)} disabled={busy || !cam.supported}>
            Connect <ChevronRight />
          </Button>
        </div>
      {/each}
    </div>
  {/if}

  <SaveFolder disabled={busy} />

  <div class="grid gap-3 sm:grid-cols-3">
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
