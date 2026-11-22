<script>
  import Cloud from "@lucide/svelte/icons/cloud";
  import CloudUpload from "@lucide/svelte/icons/cloud-upload";
  import Lock from "@lucide/svelte/icons/lock";
  import Plus from "@lucide/svelte/icons/plus";
  import Folder from "@lucide/svelte/icons/folder";
  import Trash from "@lucide/svelte/icons/trash";
  import RefreshCw from "@lucide/svelte/icons/refresh-cw";
  import ShieldCheck from "@lucide/svelte/icons/shield-check";
  import { toast } from "svelte-sonner";
  import { Button } from "$lib/components/ui/button/index.js";
  import { Badge } from "$lib/components/ui/badge/index.js";
  import { Progress } from "$lib/components/ui/progress/index.js";
  import { Checkbox } from "$lib/components/ui/checkbox/index.js";
  import { Switch } from "$lib/components/ui/switch/index.js";
  import * as RadioGroup from "$lib/components/ui/radio-group/index.js";
  import { api } from "$lib/native.js";
  import { bytes, duration, rate } from "$lib/format.js";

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

  // Adding a destination
  let adding = $state(false);
  let kind = $state("webdav");
  let form = $state({ name: "", endpoint: "", username: "", root: "Offload", region: "auto", bucket: "", access_key_id: "", path: "" });
  let secret = $state("");

  // Paid plan
  let licenseCode = $state("");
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

  async function chooseFolder() {
    const path = await api.chooseCloudFolder().catch((e) => {
      toast.error(e.message);
      return null;
    });
    if (path) {
      form.path = path;
      if (!form.name) form.name = path.split(/[\\/]/).filter(Boolean).pop();
    }
  }

  async function saveDestination() {
    const destination =
      kind === "webdav"
        ? { id: "", name: form.name, kind, endpoint: form.endpoint.trim(), username: form.username.trim(), root: form.root }
        : kind === "s3"
          ? { id: "", name: form.name, kind, endpoint: form.endpoint.trim(), region: form.region.trim(), bucket: form.bucket.trim(), access_key_id: form.access_key_id.trim(), root: form.root }
          : { id: "", name: form.name, kind, path: form.path };
    const saved = await act(() => api.cloudSaveDestination(destination, kind === "folder" ? null : secret));
    if (!saved) return;
    secret = "";
    adding = false;
    destinationId = saved.id;
    await act(() => api.cloudTestDestination(saved.id), (r) => `Connected to ${r.destination}`);
  }

  const s3Presets = [
    { label: "AWS S3", endpoint: "", region: "us-east-1", tip: "Standard AWS S3. Endpoint left blank." },
    { label: "Cloudflare R2", endpoint: "https://<account-id>.r2.cloudflarestorage.com", region: "auto", tip: "Replace <account-id> with your Cloudflare R2 Account ID." },
    { label: "Backblaze B2", endpoint: "https://s3.us-west-004.backblazeb2.com", region: "us-west-004", tip: "S3-compatible Backblaze B2 storage." },
    { label: "Wasabi", endpoint: "https://s3.wasabisys.com", region: "us-east-1", tip: "Wasabi S3 cloud storage." },
    { label: "MinIO / NAS", endpoint: "http://127.0.0.1:9000", region: "us-east-1", tip: "Local MinIO server or self-hosted S3 on NAS." },
  ];

  function applyPreset(p) {
    form.endpoint = p.endpoint;
    form.region = p.region;
    if (!form.name) form.name = p.label;
    toast.info(p.tip);
  }

  async function removeDestination(id, name) {
    if (!confirm(`Remove destination "${name}"? Any saved password in the keychain will be deleted.`)) return;
    await act(() => api.cloudRemoveDestination(id), () => `Removed ${name}`);
    if (destinationId === id) {
      destinationId = cloud?.destinations?.[0]?.id || "";
    }
  }

  async function testDestination(id) {
    await act(() => api.cloudTestDestination(id), (r) => `Connected to ${r.destination}`);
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
      <Button size="sm" onclick={() => (open = true)}><CloudUpload class="mr-1.5 size-4" />Enable Cloud Backup</Button>
    {/if}
  </div>

  {#if cloud && !cloud.plan.cloud_backup}
    <div class="mt-4 grid gap-3 rounded-lg bg-background p-3">
      <p class="text-[13px]">{cloud.plan.reason} Your files are copied to this computer as usual on every plan.</p>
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
        {#if destinations.length}
          <div class="grid gap-1">
            {#each destinations as d (d.id)}
              <div class={["flex items-center gap-2 rounded-lg px-3 py-2 transition", d.id === destinationId ? "bg-muted" : "hover:bg-muted/60"]}>
                <button
                  type="button"
                  class="flex min-w-0 flex-1 items-center gap-3 text-left"
                  onclick={() => (destinationId = d.id)}
                >
                  <span class="min-w-0 flex-1">
                    <span class="block truncate text-[14px] font-medium">{d.name}</span>
                    <span class="block truncate text-[12px] text-muted-foreground">{d.label}{d.has_secret ? "" : " · password missing"}</span>
                  </span>
                  <span class={["size-4 rounded-full border grid place-items-center shrink-0", d.id === destinationId ? "border-foreground" : "border-muted-foreground/40"]}>
                    {#if d.id === destinationId}
                      <span class="size-2 rounded-full bg-foreground"></span>
                    {/if}
                  </span>
                </button>
                <div class="flex items-center gap-1 shrink-0 ml-1">
                  <button
                    type="button"
                    class="rounded p-1 text-muted-foreground hover:bg-background hover:text-foreground transition"
                    title="Test connection"
                    disabled={busy}
                    onclick={(e) => { e.stopPropagation(); testDestination(d.id); }}
                  >
                    <RefreshCw class="size-3.5" />
                  </button>
                  <button
                    type="button"
                    class="rounded p-1 text-muted-foreground hover:bg-background hover:text-destructive transition"
                    title="Remove destination"
                    disabled={busy}
                    onclick={(e) => { e.stopPropagation(); removeDestination(d.id, d.name); }}
                  >
                    <Trash class="size-3.5" />
                  </button>
                </div>
              </div>
            {/each}
          </div>
        {/if}
        {#if adding}
          <div class="mt-2 grid gap-3 rounded-lg border p-3">
            <div class="flex flex-wrap gap-1" role="tablist" aria-label="Kind of destination">
              {#each [["webdav", "WebDAV / Nextcloud"], ["s3", "S3 / R2 / MinIO"], ["folder", "Folder / NAS"]] as [k, label]}
                <button role="tab" aria-selected={kind === k} class={["rounded-full px-3 py-1 text-[12.5px]", kind === k ? "bg-foreground text-background" : "bg-muted hover:bg-muted/70"]} onclick={() => (kind = k)}>{label}</button>
              {/each}
            </div>
            <label class="grid gap-1 text-[12.5px]">Name<input id="cloud-name" class="cloud-input" bind:value={form.name} placeholder="Studio NAS" /></label>
            {#if kind === "webdav"}
              <label class="grid gap-1 text-[12.5px]">Server address<input id="cloud-endpoint" class="cloud-input" bind:value={form.endpoint} placeholder="https://cloud.example.com/remote.php/dav/files/you" /></label>
              <div class="grid grid-cols-1 gap-3 sm:grid-cols-2">
                <label class="grid gap-1 text-[12.5px]">User name<input id="cloud-user" class="cloud-input" bind:value={form.username} autocomplete="username" /></label>
                <label class="grid gap-1 text-[12.5px]">Password or app password<input id="cloud-secret" class="cloud-input" type="password" bind:value={secret} autocomplete="current-password" /></label>
              </div>
            {:else if kind === "s3"}
              <div class="grid gap-1.5">
                <span class="text-[11.5px] font-medium text-muted-foreground">Provider Presets</span>
                <div class="flex flex-wrap gap-1">
                  {#each s3Presets as preset}
                    <button
                      type="button"
                      class="rounded-md border bg-muted/50 px-2 py-0.5 text-[11.5px] font-medium transition hover:bg-muted hover:text-foreground"
                      onclick={() => applyPreset(preset)}
                    >
                      {preset.label}
                    </button>
                  {/each}
                </div>
              </div>
              <label class="grid gap-1 text-[12.5px]">Endpoint (empty for AWS S3)<input id="cloud-endpoint" class="cloud-input font-mono text-[12px]" bind:value={form.endpoint} placeholder="https://<account>.r2.cloudflarestorage.com" /></label>
              <div class="grid grid-cols-1 gap-3 sm:grid-cols-2">
                <label class="grid gap-1 text-[12.5px]">Bucket<input id="cloud-bucket" class="cloud-input font-mono text-[12px]" bind:value={form.bucket} placeholder="my-footage-bucket" /></label>
                <label class="grid gap-1 text-[12.5px]">Region<input id="cloud-region" class="cloud-input font-mono text-[12px]" bind:value={form.region} placeholder="us-east-1" /></label>
                <label class="grid gap-1 text-[12.5px]">Access key ID<input id="cloud-key" class="cloud-input font-mono text-[12px]" bind:value={form.access_key_id} autocomplete="off" /></label>
                <label class="grid gap-1 text-[12.5px]">Secret access key<input id="cloud-secret" class="cloud-input font-mono text-[12px]" type="password" bind:value={secret} autocomplete="off" /></label>
              </div>
            {:else}
              <div class="flex items-center gap-2">
                <code class="min-w-0 flex-1 truncate rounded-md border px-2 py-1.5 font-mono text-[12px]">{form.path || "No folder chosen"}</code>
                <Button size="sm" variant="outline" onclick={chooseFolder}><Folder class="mr-1.5 size-4" />Choose…</Button>
              </div>
            {/if}
            {#if kind !== "folder"}
              <label class="grid gap-1 text-[12.5px]">Folder on server<input id="cloud-root" class="cloud-input font-mono text-[12px]" bind:value={form.root} placeholder="Offload" /></label>
              <div class="flex items-center gap-1.5 text-[11.5px] text-muted-foreground">
                <ShieldCheck class="size-3.5 text-ok shrink-0" />
                <span>Saved securely in your OS keychain (Apple Keychain / Windows Credential Manager).</span>
              </div>
            {/if}
            <div class="flex gap-2">
              <Button size="sm" disabled={busy} onclick={saveDestination}>Save and test</Button>
              <Button size="sm" variant="ghost" onclick={() => (adding = false)}>Cancel</Button>
            </div>
          </div>
        {:else}
          <Button size="sm" variant="outline" class="mt-2" onclick={() => (adding = true)}><Plus class="mr-1.5 size-4" />Add destination</Button>
        {/if}
      </div>

      <!-- 2. What -->
      <div>
        <div class="mb-2 text-[13px] font-medium">What to send</div>
        <RadioGroup.Root bind:value={scope} class="gap-1" aria-label="What to send">
          {#each [["all", `The whole session (${copied.length} files)`], ["categories", "Only some kinds of clip"], ["files", "Pick files"]] as [value, label]}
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
