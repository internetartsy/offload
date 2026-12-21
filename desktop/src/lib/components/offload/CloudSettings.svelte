<script>
  import Cloud from "@lucide/svelte/icons/cloud";
  import ExternalLink from "@lucide/svelte/icons/external-link";
  import Lock from "@lucide/svelte/icons/lock";
  import { toast } from "svelte-sonner";
  import { Button } from "$lib/components/ui/button/index.js";
  import { Badge } from "$lib/components/ui/badge/index.js";
  import { api, followLinkKeys, inTauri } from "$lib/native.js";
  import { PRICING_URL } from "$lib/plans.js";
  import CloudDestinations from "./CloudDestinations.svelte";

  /**
   * Cloud backup in Settings: the plan, and the places a copy can be sent on
   * to. Choosing *what* to send still belongs to a finished copy, where the
   * files are — this is only the setting up, so it can be done before the
   * first camera is ever connected.
   *
   * The engine checks the plan on every call that adds, tests or uploads
   * (`require_cloud_plan`), and returns no destinations at all on the free
   * plan. The lock here is a courtesy, not the check.
   */
  let cloud = $state(null);
  let code = $state("");
  // An offload://license?key=… link fills the key in; Activate stays the
  // person's step, so a link never turns a plan on by itself.
  $effect(() => {
    let stop = () => {};
    let gone = false;
    followLinkKeys((key) => {
      code = key;
      toast.info("License key filled in from the link. Press Activate to use it.");
    }).then((s) => (gone ? s() : (stop = s)));
    return () => {
      gone = true;
      stop();
    };
  });
  let busy = $state(false);

  // Upload cap in Mbit/s; empty means no cap. Takes effect on the next upload.
  let cap = $state("");
  let capLoaded = false;
  $effect(() => {
    if (cloud && !capLoaded) {
      capLoaded = true;
      cap = cloud.upload_limit ? String(cloud.upload_limit) : "";
    }
  });

  async function saveCap() {
    const n = cap.trim() ? Number(cap) : null;
    if (n !== null && (!Number.isInteger(n) || n < 0)) {
      toast.error("Enter a whole number of megabits a second, or leave it empty.");
      return;
    }
    try {
      const r = await api.cloudSetUploadLimit(n || null);
      const m = r?.upload_limit;
      toast.success(m ? `Uploads capped at ${m} Mbit/s.` : "Uploads use the full connection.");
    } catch (e) {
      toast.error(e.message);
    }
  }

  const paid = $derived(Boolean(cloud?.plan?.cloud_backup));
  const destinations = $derived(cloud?.destinations || []);

  async function refresh() {
    if (!inTauri) return;
    try {
      cloud = await api.cloudState();
    } catch (e) {
      toast.error(e.message);
    }
  }
  refresh();

  // A plan can end while the app sits open; re-read now and then so the
  // section locks itself rather than showing a plan that has run out.
  $effect(() => {
    const t = setInterval(refresh, 60_000);
    return () => clearInterval(t);
  });

  async function activate() {
    busy = true;
    try {
      const r = await api.licenseActivate(code);
      if (r?.active) {
        code = "";
        toast.success(`Cloud backup is on until ${r.expires_at.slice(0, 10)}.`);
      }
      await refresh();
    } catch (e) {
      toast.error(e.message);
    } finally {
      busy = false;
    }
  }

  async function getPlan() {
    try {
      await api.openUrl(PRICING_URL);
    } catch (e) {
      toast.error(e.message);
    }
  }
</script>

<section class="rounded-2xl border bg-card p-5 shadow-sm" aria-labelledby="cloud-settings-title">
  <div class="flex items-start gap-3">
    <span class="grid size-9 shrink-0 place-items-center rounded-xl bg-background text-rec"><Cloud class="size-[18px]" /></span>
    <div class="min-w-0 flex-1">
      <h3 id="cloud-settings-title" class="flex flex-wrap items-center gap-2 text-title font-semibold tracking-tight">
        Cloud backup
        {#if cloud && !paid}<Badge variant="muted"><Lock class="mr-1 size-3" />Paid plans</Badge>{/if}
      </h3>
      {#if cloud?.license?.active}
        <p class="mt-0.5 text-[12px] font-medium text-ok">Paid until {cloud.license.expires_at.slice(0, 10)}</p>
      {/if}
      <p class="mt-0.5 text-[13px] text-muted-foreground">
        Set up where finished copies can be sent on: Nextcloud or any WebDAV server, S3-compatible storage, or a NAS folder. Copying from the camera works on every plan.
      </p>
    </div>
  </div>

  {#if !inTauri}
    <p class="mt-4 text-[13px] text-muted-foreground">Cloud settings need the Offload app.</p>
  {:else if cloud && !paid}
    <div class="mt-4 grid gap-3 rounded-lg bg-background p-3">
      <div class="flex flex-wrap items-center justify-between gap-3">
        <p class="text-[13px]">{cloud.plan.reason}</p>
        <Button size="sm" onclick={getPlan}><ExternalLink class="mr-1.5 size-3.5" />Get a plan</Button>
      </div>
      <form class="flex flex-wrap gap-2" onsubmit={(e) => { e.preventDefault(); if (code.trim()) activate(); }}>
        <label class="sr-only" for="settings-license">License key</label>
        <input id="settings-license" class="cloud-input min-w-0 flex-1 font-mono" bind:value={code} placeholder="OFFL-XXXX-XXXX-XXXX-XXXX" autocomplete="off" spellcheck="false" />
        <Button size="sm" type="submit" disabled={busy || !code.trim()}>Activate</Button>
      </form>
    </div>
  {:else if cloud}
    <div class="mt-4">
      <div class="mb-2 text-[13px] font-medium">Destinations</div>
      {#if !destinations.length}
        <p class="mb-1 text-[13px] text-muted-foreground">None yet. Add one and Offload can send copies on once a transfer finishes.</p>
      {/if}
      <CloudDestinations {destinations} googleDrive={cloud?.google_drive} mode="manage" onchange={refresh} />
      <form class="mt-4 flex flex-wrap items-center gap-2" onsubmit={(e) => { e.preventDefault(); saveCap(); }}>
        <label class="text-[13px] font-medium" for="settings-upload-cap">Upload speed cap</label>
        <input id="settings-upload-cap" class="cloud-input w-24" bind:value={cap} inputmode="numeric" placeholder="No cap" autocomplete="off" />
        <span class="text-[13px] text-muted-foreground">Mbit/s</span>
        <Button size="sm" variant="outline" type="submit">Save</Button>
      </form>
      <p class="mt-3 text-[12px] text-muted-foreground">
        What to send is chosen after a copy finishes, on the Transfer tab. Files on this computer are only ever read, never moved or deleted.
      </p>
    </div>
  {/if}
</section>
