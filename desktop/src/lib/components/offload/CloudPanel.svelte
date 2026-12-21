<script>
  import Cloud from "@lucide/svelte/icons/cloud";
  import CloudUpload from "@lucide/svelte/icons/cloud-upload";
  import ExternalLink from "@lucide/svelte/icons/external-link";
  import Lock from "@lucide/svelte/icons/lock";
  import { toast } from "svelte-sonner";
  import { Button } from "$lib/components/ui/button/index.js";
  import { Badge } from "$lib/components/ui/badge/index.js";
  import { Progress } from "$lib/components/ui/progress/index.js";
  import { Checkbox } from "$lib/components/ui/checkbox/index.js";
  import { Switch } from "$lib/components/ui/switch/index.js";
  import * as RadioGroup from "$lib/components/ui/radio-group/index.js";
  import { api, followLinkKeys } from "$lib/native.js";
  import { bytes, duration, rate } from "$lib/format.js";
  import { PRICING_URL } from "$lib/plans.js";
  import CloudDestinations from "./CloudDestinations.svelte";

  /**
   * Cloud backup, shown once a copy is done (paid plans): pick a destination,
   * pick what to send, then watch it upload in the background. The copies on
   * this computer are only read, never moved or deleted.
   */
  let { job } = $props();

  let cloud = $state(null);
  let open = $state(false);
  let busy = $state(false);

  // What to send
  let scope = $state("all"); // all | categories | files
  let pickedCategories = $state([]);
  let slowOnly = $state(false);
  let pickedFiles = $state([]);
  let destinationId = $state("");
  let autoSync = $state(false);

  // Paid plan
  let licenseCode = $state("");
  // An offload://license?key=… link fills the key in; Activate stays the
  // person's step, so a link never turns a plan on by itself.
  $effect(() => {
    let stop = () => {};
    let gone = false;
    followLinkKeys((key) => {
      licenseCode = key;
      toast.info("License key filled in from the link. Press Activate to use it.");
    }).then((s) => (gone ? s() : (stop = s)));
    return () => {
      gone = true;
      stop();
    };
  });
  let buyBusy = $state(false);

  async function openCheckout() {
    buyBusy = true;
    try {
      await api.openUrl(PRICING_URL);
    } catch (e) {
      toast.error(e.message);
    } finally {
      buyBusy = false;
    }
  }

  async function activate() {
    const r = await act(() => api.licenseActivate(licenseCode));
    if (r?.active) {
      licenseCode = "";
      toast.success(`Cloud backup is on until ${r.expires_at.slice(0, 10)}.`);
    }
  }

  const copied = $derived(job.files.filter((f) => f.status === "done" && f.local));
  const categories = $derived(
    [...new Set(copied.map((f) => f.category))].map((c) => ({ name: c, count: copied.filter((f) => f.category === c).length })),
  );
  const chosen = $derived(
    scope === "files"
      ? copied.filter((f) => pickedFiles.includes(f.local))
      : copied.filter(
          (f) => (scope === "all" || pickedCategories.includes(f.category)) && (!slowOnly || scope === "all" || f.slow_motion),
        ),
  );
  const chosenBytes = $derived(chosen.reduce((n, f) => n + f.size, 0));
  const upload = $derived(cloud?.upload);
  const uploading = $derived(upload?.phase === "uploading");
  const destinations = $derived(cloud?.destinations || []);
  const pct = $derived(upload?.totals.bytes ? Math.min(100, (upload.totals.sent / upload.totals.bytes) * 100) : 0);

  async function refresh() {
    try {
      cloud = await api.cloudState();
      if (!destinationId && cloud.destinations.length) destinationId = cloud.destinations[0].id;
    } catch (e) {
      toast.error(e.message);
    }
  }

  $effect(() => {
    refresh();
  });

  // Poll while an upload runs.
  $effect(() => {
    if (!uploading) return;
    const t = setInterval(refresh, 1000);
    return () => clearInterval(t);
  });

  // Auto-stream to cloud when local copy completes
  $effect(() => {
    if (job.phase === "done" && autoSync && destinationId && !upload && !busy && chosen.length) {
      start();
    }
  });

  // Idle license check: re-read cloud state every 60 s when no upload is
  // running so the panel locks automatically when a plan expires mid-session.
  $effect(() => {
    if (uploading) return; // the 1 s upload poll already covers this
    const t = setInterval(refresh, 60_000);
    return () => clearInterval(t);
  });

  async function act(fn, done) {
    busy = true;
    try {
      const r = await fn();
      if (done) toast.success(done(r));
      await refresh();
      return r;
    } catch (e) {
      toast.error(e.message);
    } finally {
      busy = false;
    }
  }

  function selection() {
    if (scope === "files") return { files: pickedFiles };
    if (scope === "categories") return { categories: pickedCategories, slow_motion_only: slowOnly };
    return {};
  }

  const start = () => act(() => api.cloudStart(destinationId, selection()));

  function toggle(list, value) {
    return list.includes(value) ? list.filter((v) => v !== value) : [...list, value];
  }

  const statusText = {
    queued: "Waiting",
    uploading: "Uploading",
    done: "In the cloud",
    skipped: "Already there",
    error: "Failed",
  };
</script>

<section class="rounded-2xl border bg-card p-5" aria-labelledby="cloud-title">
  <div class="flex items-start gap-3">
    <span class="grid size-9 shrink-0 place-items-center rounded-xl bg-background text-rec"><Cloud class="size-[18px]" /></span>
    <div class="min-w-0 flex-1">
      <h3 id="cloud-title" class="flex flex-wrap items-center gap-2 text-[15px] font-semibold tracking-tight">
        Cloud backup
        {#if cloud && !cloud.plan.cloud_backup}<Badge variant="muted"><Lock class="mr-1 size-3" />Paid plans</Badge>{/if}
      </h3>
      {#if cloud?.license?.active}<p class="mt-0.5 text-[12px] font-medium text-ok">Paid until {cloud.license.expires_at.slice(0, 10)}</p>{/if}
      <p class="mt-0.5 text-[13px] text-muted-foreground">
        Send finished copies on to your own cloud: Nextcloud or any WebDAV server, S3-compatible storage, or a NAS folder.
      </p>
      {#if cloud?.plan.cloud_backup && destinations.length > 0}
        <div class="mt-2 flex items-center gap-2 text-[12px] text-muted-foreground">
          <Switch checked={autoSync} onCheckedChange={(v) => (autoSync = v)} aria-label="Auto-stream to cloud" />
          <span>Auto-stream to cloud after local copy</span>
        </div>
      {/if}
    </div>
    {#if cloud?.plan.cloud_backup && !upload && !open && copied.length}
      <Button size="sm" onclick={() => (open = true)}><CloudUpload class="mr-1.5 size-4" />Enable cloud backup</Button>
    {/if}
  </div>

  {#if cloud && !cloud.plan.cloud_backup}
    <div class="mt-4 grid gap-3 rounded-lg bg-background p-3">
      <div class="flex flex-wrap items-center justify-between gap-3">
        <p class="text-[13px]">{cloud.plan.reason} Your files are copied to this computer as usual on every plan.</p>
        <Button size="sm" disabled={buyBusy} onclick={openCheckout}>
          <ExternalLink class="mr-1.5 size-3.5" />Get a plan
        </Button>
      </div>
      <form class="flex flex-wrap gap-2" onsubmit={(e) => { e.preventDefault(); if (licenseCode.trim()) activate(); }}>
        <label class="sr-only" for="license-code">License key</label>
        <input id="license-code" class="cloud-input min-w-0 flex-1 font-mono" bind:value={licenseCode} placeholder="OFFL-XXXX-XXXX-XXXX-XXXX" autocomplete="off" spellcheck="false" />
        <Button size="sm" type="submit" disabled={busy || !licenseCode.trim()}>Activate</Button>
      </form>
    </div>
  {:else if upload?.phase === "interrupted"}
    <div class="mt-4 flex flex-wrap items-center justify-between gap-3 rounded-lg bg-background p-3">
      <span class="text-[13px]">An upload to {upload.destination} stopped when Offload closed. {upload.totals.waiting} files left.</span>
      <Button size="sm" disabled={busy} onclick={() => act(() => api.cloudResumeInterrupted())}>Resume upload</Button>
    </div>
  {:else if upload}
    <div class="mt-4 rounded-lg bg-background p-4">
      <div class="flex items-baseline justify-between gap-3">
        <div class="text-sm font-medium tabular-nums">
          {upload.phase === "done" ? "Backed up" : upload.phase === "cancelled" ? "Cancelled" : upload.paused ? "Paused" : "Uploading"} to {upload.destination}
        </div>
        <div class="text-[13px] tabular-nums text-muted-foreground">{bytes(upload.totals.sent)} / {bytes(upload.totals.bytes)}</div>
      </div>
      <Progress value={pct} class={["mt-3 h-1.5", upload.phase === "done" && "[&>[data-slot=progress-indicator]]:bg-ok"]} />
      <div class="mt-2 flex flex-wrap justify-between gap-2 text-[12px] tabular-nums text-muted-foreground">
        <span>
          {upload.totals.uploaded} uploaded{#if upload.totals.skipped} · {upload.totals.skipped} already there{/if}{#if upload.totals.failed} · {upload.totals.failed} failed{/if}
        </span>
        <span>{uploading && !upload.paused ? `${rate(upload.totals.rate)}${upload.totals.eta_seconds ? ` · ${duration(upload.totals.eta_seconds)} left` : ""}` : ""}</span>
      </div>
      {#if uploading}
        <div class="mt-3 flex gap-2">
          {#if upload.paused}
            <Button size="sm" variant="outline" disabled={busy} onclick={() => act(() => api.cloudResume())}>Resume</Button>
          {:else}
            <Button size="sm" variant="outline" disabled={busy} onclick={() => act(() => api.cloudPause())}>Pause</Button>
          {/if}
          <Button size="sm" variant="ghost" disabled={busy} onclick={() => act(() => api.cloudCancel())}>Cancel</Button>
        </div>
      {:else}
        <div class="mt-3"><Button size="sm" variant="outline" onclick={() => { cloud.upload = null; open = true; }}>Send more</Button></div>
      {/if}
    </div>
    <ul class="mt-3 max-h-56 divide-y overflow-y-auto rounded-lg border text-[13px]">
      {#each upload.items as item (item.local)}
        <li class="flex items-center gap-3 px-3 py-2">
          <span class="min-w-0 flex-1 truncate font-mono text-[12px]" title={item.remote}>{item.name}</span>
          {#if item.status === "uploading"}
            <span class="tabular-nums text-muted-foreground">{Math.floor((item.sent / item.size) * 100)}%</span>
          {/if}
          <Badge variant={item.status === "done" || item.status === "skipped" ? "success" : item.status === "error" ? "destructive" : "muted"} title={item.error || (item.verified ? "Size checked against the cloud copy" : "")}>
            {statusText[item.status] || item.status}{item.verified && item.status === "done" ? " ✓" : ""}
          </Badge>
        </li>
      {/each}
    </ul>
  {:else if open}
    <div class="mt-5 grid gap-5">
      <!-- 1. Where -->
      <div>
        <div class="mb-2 text-[13px] font-medium">Send to</div>
        <CloudDestinations {destinations} googleDrive={cloud?.google_drive} mode="pick" bind:selected={destinationId} disabled={busy} onchange={refresh} />
      </div>

      <!-- 2. What -->
      <div>
        <div class="mb-2 text-[13px] font-medium">What to send</div>
        <RadioGroup.Root bind:value={scope} class="gap-1" aria-label="What to send">
          {#each [["all", `The whole session (${copied.length} files)`], ["categories", "Only some kinds of clip"], ["files", "Pick files"]] as [value, label] (value)}
            <label class="flex cursor-pointer items-center gap-3 rounded-lg px-3 py-1.5 hover:bg-muted/60">
              <RadioGroup.Item {value} />
              <span class="text-[13.5px]">{label}</span>
            </label>
          {/each}
        </RadioGroup.Root>
        {#if scope === "categories"}
          <div class="mt-2 grid gap-1.5 pl-3">
            {#each categories as c (c.name)}
              <label class="flex items-center gap-2 text-[13px]">
                <Checkbox checked={pickedCategories.includes(c.name)} onCheckedChange={() => (pickedCategories = toggle(pickedCategories, c.name))} />
                {c.name} <span class="text-muted-foreground">({c.count})</span>
              </label>
            {/each}
            <label class="mt-1 flex items-center gap-2 text-[13px]">
              <Switch checked={slowOnly} onCheckedChange={(v) => (slowOnly = v)} aria-label="Slow motion only" /> Slow motion only
            </label>
          </div>
        {:else if scope === "files"}
          <ul class="mt-2 max-h-48 divide-y overflow-y-auto rounded-lg border">
            {#each copied as f (f.local)}
              <li>
                <label class="flex items-center gap-2 px-3 py-1.5 text-[12.5px]">
                  <Checkbox checked={pickedFiles.includes(f.local)} onCheckedChange={() => (pickedFiles = toggle(pickedFiles, f.local))} />
                  <span class="min-w-0 flex-1 truncate font-mono">{f.name}</span>
                  <span class="shrink-0 tabular-nums text-muted-foreground">{bytes(f.size)}</span>
                </label>
              </li>
            {/each}
          </ul>
        {/if}
      </div>

      <div class="flex flex-wrap items-center gap-3">
        <Button disabled={busy || !destinationId || !chosen.length} onclick={start}>
          <CloudUpload class="mr-1.5 size-4" />Send {chosen.length} {chosen.length === 1 ? "file" : "files"} · {bytes(chosenBytes)}
        </Button>
        <span class="text-[12px] text-muted-foreground">Uploads in the background; you can keep using Offload.</span>
      </div>
    </div>
  {/if}
</section>

<style>
  :global(.cloud-input) {
    height: 34px;
    border-radius: 8px;
    border: 1px solid var(--border);
    background: var(--background);
    padding: 0 10px;
    font-size: 13px;
    color: var(--foreground);
  }
  :global(.cloud-input:focus-visible) {
    outline: 2px solid var(--ring);
    outline-offset: 1px;
  }
</style>
