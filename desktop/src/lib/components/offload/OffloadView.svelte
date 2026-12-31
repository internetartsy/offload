<script>
  import NumberFlow from "@number-flow/svelte";
  import { fileManager, wifiHint } from "$lib/platform.js";
  import ArrowLeft from "@lucide/svelte/icons/arrow-left";
  import Camera from "@lucide/svelte/icons/camera";
  import Folder from "@lucide/svelte/icons/folder";
  import Pause from "@lucide/svelte/icons/pause";
  import Play from "@lucide/svelte/icons/play";
  import ExternalLink from "@lucide/svelte/icons/external-link";
  import { toast } from "svelte-sonner";
  import { Button } from "$lib/components/ui/button/index.js";
  import { Badge } from "$lib/components/ui/badge/index.js";
  import { Progress } from "$lib/components/ui/progress/index.js";
  import { api, copyText } from "$lib/native.js";
  import { PRICING_URL } from "$lib/plans.js";
  import { bytes, duration, rate } from "$lib/format.js";
  import Stepper from "./Stepper.svelte";
  import FileList from "./FileList.svelte";
  import CopyField from "./CopyField.svelte";
  import CloudPanel from "./CloudPanel.svelte";

  /** One transfer, from pairing to done: steps, choosing, progress, the files, the log. */
  let { job, onCancel, onReset, onBack, cancelling = false } = $props();

  let pausing = $state(false);
  async function togglePause() {
    pausing = true;
    try {
      await (job.paused ? api.resume() : api.pause());
    } catch (e) {
      toast.error(e.message);
    } finally {
      pausing = false;
    }
  }

  const TITLES = {
    starting: "Starting…",
    pairing: "Pairing with your camera",
    approve: "Check your camera",
    joining: "Joining the camera's Wi-Fi",
    manual_join: "One step for you",
    listing: "Reading the card",
    choosing: "Choose what to download",
    copying: "Copying",
    done: "All done",
    error: "That didn't work",
    cancelled: "Stopped",
  };
  // Before any file moves, backing out is free: nothing is half-copied yet.
  const CONNECT = new Set(["starting", "pairing", "approve", "joining", "manual_join", "listing", "choosing"]);
  const TIPS = [
    "Keep the camera awake and within a metre or two.",
    "If a phone has the camera open in its app (DJI Mimo, GoPro Quik), close it there.",
    "Turn the camera off and on, then connect again; finished files are not copied twice.",
  ];

  const finished = $derived(["done", "error", "cancelled"].includes(job.phase));
  const copying = $derived(job.phase === "copying");
  const totals = $derived(job.totals);
  const pct = $derived(totals.bytes ? (totals.received / totals.bytes) * 100 : 0);
  let now = $state(Date.now() / 1000);
  $effect(() => {
    const t = setInterval(() => (now = Date.now() / 1000), 1000);
    return () => clearInterval(t);
  });
  const elapsed = $derived((job.finished_at || now) - job.started_at);
  // The engine publishes eta_seconds once its smoothed rate has settled, and
  // null before that, so the first seconds show nothing rather than a wild
  // guess. Older snapshots without the field fall back to the local estimate.
  const eta = $derived(
    totals.eta_seconds ?? (totals.rate > 0 ? (totals.bytes - totals.received) / totals.rate : NaN),
  );

  // The free plan's monthly allowance, when the engine reports one (null on a
  // paid or development install).
  const limit = $derived(job.limit);
  // The one-month free trial, from the plan (read once; null on a paid or
  // development install, or if it can't be read). Counted on this machine.
  let trial = $state(null);
  api
    .planState()
    .then((plan) => (trial = plan?.paid ? null : plan?.trial?.active ? plan.trial : null))
    .catch(() => {});
  async function getPlan() {
    try {
      await api.openUrl(PRICING_URL);
    } catch (e) {
      toast.error(e.message);
    }
  }

  let pathCopied = $state(false);
  async function copyPath() {
    try {
      await copyText(job.destination);
      pathCopied = true;
      setTimeout(() => (pathCopied = false), 1500);
    } catch {
      /* ignore */
    }
  }

  let logOpen = $state(false);
  let logCopied = $state(false);
  async function copyLog() {
    try {
      await copyText(job.log.join("\n"));
      logCopied = true;
      setTimeout(() => (logCopied = false), 1500);
    } catch {
      /* the text is selectable */
    }
  }
</script>

<div class="space-y-4">
  <div class="rounded-xl bg-card p-5">
    <div class="flex items-start gap-3">
      {#if CONNECT.has(job.phase)}
        <Button variant="ghost" size="icon" onclick={onBack} aria-label="Back to camera list" title="Back to camera list">
          <ArrowLeft class="size-5" />
        </Button>
      {:else}
        <span class="flex size-9 shrink-0 items-center justify-center rounded-xl bg-background"><Camera class="size-5" /></span>
      {/if}
      <div class="min-w-0 flex-1">
        <div class="flex flex-wrap items-center gap-2">
          <h2 class="text-[17px] font-semibold tracking-tight">{job.paused && copying ? "Paused" : TITLES[job.phase] || job.phase}</h2>
          {#if job.battery != null}
            <Badge variant={job.low_battery ? "destructive" : "outline"} class="text-[11px] font-mono">
              Battery: {job.battery}%
            </Badge>
          {/if}
          {#if job.phase === "done"}<Badge variant="success">Finished</Badge>{/if}
          {#if job.phase === "error"}<Badge variant="destructive">Error</Badge>{/if}
        </div>
        <div class="mt-0.5 truncate text-[13px] text-muted-foreground">
          {job.camera.model}{job.camera.name && job.camera.name !== job.camera.model ? ` · ${job.camera.name}` : ""}
        </div>
      </div>
      {#if copying}
        <Button size="sm" onclick={togglePause} disabled={pausing}>
          {#if job.paused}<Play />Resume{:else}<Pause />Pause{/if}
        </Button>
      {/if}
      {#if !finished}
        <Button variant="outline" size="sm" onclick={onCancel} disabled={cancelling}>Cancel</Button>
      {:else}
        <Button size="sm" onclick={onReset}>{job.phase === "done" ? "New copy" : "Start over"}</Button>
      {/if}
    </div>

    {#if limit}
      {#if limit.reached}
        <div class="mt-4 flex flex-wrap items-center gap-3 rounded-lg border border-primary/30 bg-primary/10 p-3" role="status">
          <div class="min-w-0 flex-1 text-[13px]">
            <strong class="text-foreground">Free limit reached</strong>
            <span class="text-muted-foreground"> — after the free month, the free plan copies {limit.cap} clips a month. The rest are waiting; a plan copies without limit.</span>
          </div>
          <Button size="sm" onclick={getPlan}><ExternalLink class="mr-1.5 size-3.5" />Get a plan</Button>
        </div>
      {:else}
        <div class="mt-4 flex items-center justify-between gap-3 rounded-lg border bg-background px-3 py-2 text-[12.5px]">
          <span class="tabular-nums text-muted-foreground"><span class="font-medium text-foreground">{limit.used} of {limit.cap}</span> free clips this month</span>
          <button class="font-medium text-primary hover:underline" onclick={getPlan}>Get a plan</button>
        </div>
      {/if}
    {/if}
    {#if !limit && trial}
      <div class="mt-4 flex items-center justify-between gap-3 rounded-lg border bg-background px-3 py-2 text-[12.5px]">
        <span class="tabular-nums text-muted-foreground"><span class="font-medium text-foreground">Free month: {trial.days_left} {trial.days_left === 1 ? "day" : "days"} left</span> of unlimited copying</span>
        <button class="font-medium text-primary hover:underline" onclick={getPlan}>Get a plan</button>
      </div>
    {/if}

    {#if job.low_battery}
      <div class="mt-4 flex items-center gap-3 rounded-lg border border-amber-500/30 bg-amber-500/10 p-3 text-[12.5px] text-amber-900 dark:text-amber-200" role="alert">
        <strong>Low camera battery ({job.battery}%):</strong> Connect the camera to a charger to prevent sudden power-off during file transfer.
      </div>
    {/if}

    {#if job.phase === "pairing"}
      <div class="mt-4 flex items-center gap-4 rounded-lg border border-primary/30 bg-primary/10 p-4 text-foreground">
        <div class="relative flex h-12 w-9 shrink-0 items-center justify-center rounded-md border-2 border-primary">
          <Camera class="size-5 text-primary" />
        </div>
        <div class="min-w-0 flex-1">
          <div class="text-[15px] font-semibold">Stay on the camera's connect screen</div>
          <div class="mt-0.5 text-[13px] text-muted-foreground">
            Keep camera screen showing <em>"Stay on current screen until complete"</em> ({job.camera?.name || "e.g. OsmoPocket4P"}).
          </div>
        </div>
      </div>
    {/if}

    {#if job.phase === "approve"}
      <div class="mt-4 flex items-center gap-4 rounded-lg bg-primary p-4 text-primary-foreground">
        <div class="relative flex h-12 w-9 shrink-0 items-center justify-center rounded-md border-2 border-current">
          <span class="text-lg font-semibold">✓</span>
          <span class="absolute -inset-1 animate-ping rounded-md border border-current opacity-30"></span>
        </div>
        <div>
          <div class="text-[15px] font-semibold">Tap ✓ on the camera's screen</div>
          <div class="mt-0.5 text-[13px] opacity-75">It asks once whether to trust this computer. Next time it connects without asking.</div>
        </div>
      </div>
    {/if}

    {#if job.phase === "manual_join" && job.wifi.password}
      <div class="mt-4 rounded-lg border border-amber-200 bg-amber-50/60 p-4 dark:border-amber-500/20 dark:bg-amber-500/5">
        <!-- The only step a tablet always needs: iPadOS and Android keep
             joining a network to themselves, so the person taps it in
             Settings and the copy picks up from there. -->
        <div class="text-sm font-medium text-amber-900 dark:text-amber-200">
          {wifiHint ?? "Join this network from the Wi-Fi menu."} Offload carries on by itself once you're connected.
        </div>
        <div class="mt-3 grid gap-3 sm:grid-cols-2">
          <CopyField label="Network" value={job.wifi.ssid} />
          <CopyField label="Password" value={job.wifi.password} secret />
        </div>
      </div>
    {/if}

    <div class="mt-5 border-t pt-5"><Stepper steps={job.steps} /></div>

    {#if copying || (finished && totals.files > 0)}
      <div class="mt-5 rounded-lg bg-background p-4">
        <div class="flex items-baseline justify-between gap-3">
          <div class="text-sm font-medium tabular-nums">
            <NumberFlow value={totals.copied} /> of {totals.new} chosen files
            {#if totals.skipped}<span class="font-normal text-muted-foreground"> · {totals.skipped} already here</span>{/if}
            {#if totals.stopped}<span class="font-normal text-muted-foreground"> · {totals.stopped} stopped</span>{/if}
          </div>
          <div class="text-[13px] tabular-nums text-muted-foreground">{bytes(totals.received)} / {bytes(totals.bytes)}</div>
        </div>
        <Progress value={pct} class={["mt-3 h-1.5", job.phase === "done" && "[&>[data-slot=progress-indicator]]:bg-ok", job.paused && "[&>[data-slot=progress-indicator]]:bg-muted-foreground"]} />
        <div class="mt-2 flex justify-between text-[12px] tabular-nums text-muted-foreground">
          <span>{copying ? (job.paused ? "Paused · resume any time" : rate(totals.rate)) : `Took ${duration(elapsed)}`}</span>
          <span>{copying && !job.paused && eta > 0 ? `${duration(eta)} left` : totals.failed ? `${totals.failed} failed` : ""}</span>
        </div>
      </div>
    {/if}

    {#if job.phase === "done"}
      <div class="mt-4 flex items-center gap-3 rounded-lg border py-1.5 pl-3 pr-1.5">
        <Folder class="size-4 shrink-0 text-muted-foreground" />
        <code class="min-w-0 flex-1 truncate font-mono text-[12.5px]" title={job.destination}>{job.destination}</code>
        <Button variant="ghost" size="sm" onclick={copyPath}>{pathCopied ? "Copied" : "Copy"}</Button>
        <Button variant="outline" size="sm" onclick={() => api.reveal(job.destination).catch((e) => toast.error(e.message))}>
          Show in {fileManager}
        </Button>
      </div>
    {/if}

    {#if job.phase === "error" && job.error}
      <div class="mt-4 rounded-lg border border-rec/25 bg-rec/5 p-4">
        <div class="text-sm font-medium text-rec">{job.error}</div>
        <ul class="mt-2 list-disc space-y-1 pl-5 text-[13px] text-foreground/75">
          {#each TIPS as tip (tip)}<li>{tip}</li>{/each}
        </ul>
      </div>
    {/if}
  </div>

  {#if job.phase === "done"}<CloudPanel {job} />{/if}

  <!-- Keyed on the job so a new copy gets fresh filters and scroll, not the last one's. -->
  {#if job.files.length}
    {#key job.started_at}<FileList files={job.files} phase={job.phase} destination={job.destination} />{/key}
  {/if}

  {#if job.log?.length}
    <div>
      <div class="flex items-center justify-between">
        <button class="text-[13px] font-medium text-muted-foreground hover:text-foreground" onclick={() => (logOpen = !logOpen)} aria-expanded={logOpen}>
          {logOpen ? "Hide" : "Show"} technical log
        </button>
        {#if logOpen}
          <button class="text-[12px] text-muted-foreground hover:text-foreground" onclick={copyLog}>{logCopied ? "Copied" : "Copy log"}</button>
        {/if}
      </div>
      {#if logOpen}
        <pre class="mt-2 max-h-64 overflow-auto rounded-lg border bg-background p-3 font-mono text-[11.5px] leading-relaxed text-muted-foreground">{job.log.join("\n")}</pre>
      {/if}
    </div>
  {/if}
</div>
