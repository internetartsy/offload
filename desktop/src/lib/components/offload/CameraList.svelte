<script>
  import Check from "@lucide/svelte/icons/check";
  import Search from "@lucide/svelte/icons/search";
  import Camera from "@lucide/svelte/icons/camera";
  import SectionHead from "./SectionHead.svelte";
  import { api, inTauri } from "$lib/native.js";

  /**
   * Every camera Offload has an answer for, read from the engine's one table
   * (`camera/support.rs`), grouped by how its clips get across. Answers "does
   * my camera work" before anyone scans, including for bodies the scan can't see.
   */
  let cameras = $state(null);
  let query = $state("");

  if (inTauri) {
    api
      .supportedCameras()
      .then((res) => (cameras = res.cameras))
      .catch(() => (cameras = []));
  }

  const ROUTES = [
    { route: "direct", title: "Copies straight from the camera", hint: "Bluetooth to pair, then the camera's own Wi-Fi. No phone needed." },
    { route: "planned", title: "Being built", hint: null },
    { route: "phone", title: "Through your phone (coming soon)", hint: "No direct route. The camera's own app saves clips to your phone, and the phone route will bring them on to your computer; it isn't in the app yet." },
  ];

  const matches = (c) => {
    const q = query.trim().toLowerCase();
    return !q || `${c.vendor} ${c.name}`.toLowerCase().includes(q);
  };

  // route → [{ vendor, cameras }], vendors in the table's own order.
  const groups = $derived(
    ROUTES.map((r) => {
      const byVendor = new Map();
      for (const c of (cameras || []).filter((c) => c.route === r.route && matches(c))) {
        if (!byVendor.has(c.vendor)) byVendor.set(c.vendor, []);
        byVendor.get(c.vendor).push(c);
      }
      const notes = [...new Set((cameras || []).filter((c) => c.route === r.route && c.note).map((c) => c.note))];
      return { ...r, vendors: [...byVendor].map(([vendor, list]) => ({ vendor, list })), notes };
    }).filter((g) => g.vendors.length),
  );
</script>

<section class="rounded-2xl border bg-card p-5 shadow-sm" aria-labelledby="cameras-title">
  <SectionHead icon={Camera} title="Supported cameras" id="cameras-title">Which cameras Offload works with, and how their clips get to this computer.</SectionHead>

  {#if !inTauri}
    <p class="mt-4 text-[13px] text-muted-foreground">The camera list comes from the app.</p>
  {:else if cameras === null}
    <p class="mt-4 text-[13px] text-muted-foreground" role="status">Loading…</p>
  {:else}
    <label class="mt-4 flex items-center gap-2 rounded-xl border bg-background px-3 py-2">
      <Search class="size-4 shrink-0 text-muted-foreground" aria-hidden="true" />
      <input class="min-w-0 flex-1 bg-transparent text-[13px] outline-none" placeholder="Find your camera" aria-label="Find your camera" bind:value={query} />
    </label>

    {#if !groups.length}
      <p class="mt-4 text-[13px] text-muted-foreground">Offload doesn't know "{query.trim()}" yet.</p>
    {/if}

    {#each groups as g (g.route)}
      <div class="mt-5">
        <h3 class="text-[13px] font-semibold">{g.title}</h3>
        {#if g.hint}<p class="mt-0.5 text-[12px] text-muted-foreground">{g.hint}</p>{/if}
        {#if g.route === "planned"}
          {#each g.notes as note (note)}<p class="mt-0.5 text-[12px] text-muted-foreground">{note}</p>{/each}
        {/if}
        <div class="mt-2 divide-y overflow-hidden rounded-xl border bg-card">
          {#each g.vendors as v (v.vendor)}
            <div class="flex items-start gap-3 px-3.5 py-2.5">
              <span class="w-20 shrink-0 text-[12px] font-medium">{v.vendor}</span>
              <div class="flex min-w-0 flex-wrap gap-1.5">
                {#each v.list as cam (cam.name)}
                  <span class="inline-flex items-center gap-1 rounded-md border px-2 py-0.5 text-[11.5px]" title={cam.note || undefined}>
                    {cam.name}
                    {#if cam.verified}<Check class="size-3 text-emerald-600 dark:text-emerald-400" aria-label="tested" />{/if}
                  </span>
                {/each}
              </div>
            </div>
          {/each}
        </div>
      </div>
    {/each}

    {#if groups.some((g) => g.route === "direct")}
      <p class="mt-3 flex items-center gap-1.5 text-[11.5px] text-muted-foreground">
        <Check class="size-3 text-emerald-600 dark:text-emerald-400" aria-hidden="true" /> Copied from on real hardware.
      </p>
    {/if}
  {/if}
</section>
