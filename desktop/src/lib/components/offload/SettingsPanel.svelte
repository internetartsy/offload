<script>
  import { toast } from "svelte-sonner";
  import { api, inTauri, OUTSIDE_APP } from "$lib/native.js";
  import { Switch } from "$lib/components/ui/switch/index.js";
  import SaveFolder from "./SaveFolder.svelte";
  import SecondCopy from "./SecondCopy.svelte";
  import CloudSettings from "./CloudSettings.svelte";
  import HistoryPanel from "./HistoryPanel.svelte";
  import CameraList from "./CameraList.svelte";
  import SectionHead from "./SectionHead.svelte";
  import Folder from "@lucide/svelte/icons/folder";
  import HardDrive from "@lucide/svelte/icons/hard-drive";
  import FolderTree from "@lucide/svelte/icons/folder-tree";
  import ShieldCheck from "@lucide/svelte/icons/shield-check";

  /** Settings tab: where copies go and how they are filed. `busy` locks both while a copy runs. */
  let { busy = false } = $props();

  // The page's groups, in order: the jump bar and the headings read this.
  const GROUPS = [
    { id: "settings-where", label: "Where copies go" },
    { id: "settings-how", label: "How they're copied" },
    { id: "settings-cameras", label: "Cameras" },
    { id: "settings-cloud", label: "Cloud" },
  ];
  // Scroll, don't navigate: the window has no routes, and a #hash would stay behind.
  function jump(e, id) {
    e.preventDefault();
    document.getElementById(id)?.scrollIntoView({ behavior: matchMedia("(prefers-reduced-motion: reduce)").matches ? "auto" : "smooth", block: "start" });
  }

  let settings = $state(null);
  const mode = $derived(settings?.sort_mode ?? (settings?.sort_by_quality === false ? "flat" : "by_date_and_quality"));

  // Two independent switches compose into the engine's four sort modes.
  const byDay = $derived(mode === "by_date" || mode === "by_date_and_quality");
  const byQuality = $derived(mode === "by_quality" || mode === "by_date_and_quality");
  const modeFor = (day, quality) =>
    day && quality ? "by_date_and_quality" : day ? "by_date" : quality ? "by_quality" : "flat";

  // The day folder is the day the clip was shot, read from its filename, so a
  // clip shot today lands under today. Shown live so the choice is concrete.
  const today = new Date().toLocaleDateString("en-CA"); // YYYY-MM-DD, local
  const preview = $derived([
    settings?.display || "~/Movies/Offload",
    ...(byDay ? [today] : []),
    ...(byQuality ? ["4K 60fps Landscape"] : []),
    "DJI_0001.MP4",
  ]);

  async function load() {
    if (!inTauri) return;
    try {
      settings = await api.settings();
    } catch (e) {
      toast.error(e.message);
    }
  }
  load();

  async function setVerify(on) {
    if (!settings) return;
    const before = settings;
    settings = { ...settings, verify_copies: on };
    try {
      settings = await api.setVerifyCopies(on);
    } catch (e) {
      settings = before;
      toast.error(e.message);
    }
  }

  async function choose(next) {
    if (!settings || next === mode) return;
    const before = settings;
    settings = { ...settings, sort_mode: next }; // move the switch at once
    try {
      settings = await api.setSortMode(next);
    } catch (e) {
      settings = before;
      toast.error(e.message);
    }
  }
</script>

{#snippet group(id)}
  {@const g = GROUPS.find((x) => x.id === id)}
  <h2 {id} class="-mb-1 mt-3 scroll-mt-16 px-1 text-label font-semibold uppercase tracking-[0.08em] text-muted-foreground">{g.label}</h2>
{/snippet}

<div class="grid gap-4" id="panel-settings" role="tabpanel" aria-labelledby="tab-settings">
  {#if !inTauri}
    <div class="rounded-xl border border-amber-200 bg-amber-50 p-4 text-center text-[13px] text-amber-900" role="alert">{OUTSIDE_APP}</div>
  {/if}

  <!-- Jump to a group; stays at the top while the page scrolls. -->
  <nav class="sticky top-0 z-10 -mx-2 -my-1 flex flex-wrap gap-1.5 bg-background/90 px-2 py-2 backdrop-blur" aria-label="Settings sections">
    {#each GROUPS as g (g.id)}
      <a
        href={`#${g.id}`}
        onclick={(e) => jump(e, g.id)}
        class="rounded-full border bg-card px-3 py-1 text-help font-medium text-muted-foreground transition-colors hover:text-foreground focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring"
      >{g.label}</a>
    {/each}
  </nav>

  {@render group("settings-where")}
  <section class="rounded-2xl border bg-card p-5 shadow-sm">
    <SectionHead icon={Folder} title="Save folder">Copies land here. A clip with a name already in the folder is never overwritten; the new one gets -1, -2 …</SectionHead>
    <div class="mt-4">
      <SaveFolder disabled={busy} />
    </div>
  </section>

  <section class="rounded-2xl border bg-card p-5 shadow-sm">
    <SectionHead icon={HardDrive} title="Second copy">Also copy each clip to another drive, such as a shuttle SSD or a NAS. It's copied from this computer, not the camera, so it costs no camera battery.</SectionHead>
    <div class="mt-4">
      <SecondCopy disabled={busy} />
    </div>
  </section>

  {@render group("settings-how")}
  <section class="rounded-2xl border bg-card p-5 shadow-sm">
    <SectionHead icon={FolderTree} title="How clips are filed">Applies to the next copy; clips already saved stay where they are.</SectionHead>

    <div class="mt-4 grid gap-1">
      <div class="flex items-start justify-between gap-4 rounded-xl px-3 py-2.5">
        <div class="min-w-0">
          <div class="text-[14px] font-medium" id="day-label">A folder for each day</div>
          <div class="text-[12.5px] text-muted-foreground" id="day-help">The day the clip was shot, read from its filename. Clips with no date in the name skip this folder.</div>
        </div>
        <Switch
          class="mt-1"
          aria-labelledby="day-label"
          aria-describedby="day-help"
          checked={byDay}
          disabled={!settings || busy}
          onCheckedChange={(on) => choose(modeFor(on, byQuality))}
        />
      </div>
      <div class="flex items-start justify-between gap-4 rounded-xl px-3 py-2.5">
        <div class="min-w-0">
          <div class="text-[14px] font-medium" id="quality-label">A folder for each quality</div>
          <div class="text-[12.5px] text-muted-foreground" id="quality-help">Resolution, frame rate and orientation, like 4K 60fps Landscape. Slow motion gets its own.</div>
        </div>
        <Switch
          class="mt-1"
          aria-labelledby="quality-label"
          aria-describedby="quality-help"
          checked={byQuality}
          disabled={!settings || busy}
          onCheckedChange={(on) => choose(modeFor(byDay, on))}
        />
      </div>
    </div>

    <!-- What the two switches add up to, so the choice needs no explaining. -->
    <div class="mt-3 rounded-xl bg-black/[0.04] px-3 py-2.5 dark:bg-white/[0.05]">
      <div class="text-[11.5px] font-medium uppercase tracking-wide text-muted-foreground">Where the next clip lands</div>
      <div class="mt-1.5 flex flex-wrap items-center gap-x-1 gap-y-1 font-mono text-[12px]">
        {#each preview as part, i (i)}
          {#if i > 0}<span class="text-muted-foreground" aria-hidden="true">/</span>{/if}
          <span class={i === preview.length - 1 ? "text-muted-foreground" : "font-medium"}>{part}</span>
        {/each}
      </div>
    </div>
  </section>

  <section class="rounded-2xl border bg-card p-5 shadow-sm">
    <SectionHead icon={ShieldCheck} title="Check each copy" id="verify-label" helpId="verify-help">
      Reads every saved clip back and compares it with what the camera sent, so a damaged copy is fetched again. Adds about a second per GB.
      {#if settings?.verify_copies}Checked clips are marked Verified; a clip that resumed part-way is saved but can't be checked.{/if}
      {#snippet aside()}
        <Switch
          aria-labelledby="verify-label"
          aria-describedby="verify-help"
          checked={settings?.verify_copies !== false}
          disabled={!settings || busy}
          onCheckedChange={setVerify}
        />
      {/snippet}
    </SectionHead>
  </section>

  {@render group("settings-cameras")}
  <CameraList />
  <HistoryPanel />

  {@render group("settings-cloud")}
  <CloudSettings />

  {#if busy}
    <p class="text-center text-[12.5px] text-muted-foreground" role="status">A copy is running. Folder and filing can change once it finishes.</p>
  {/if}
</div>
