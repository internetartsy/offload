<script>
  import { toast } from "svelte-sonner";
  import { api, inTauri, OUTSIDE_APP } from "$lib/native.js";
  import { Switch } from "$lib/components/ui/switch/index.js";
  import { Badge } from "$lib/components/ui/badge/index.js";
  import Lock from "@lucide/svelte/icons/lock";
  import SaveFolder from "./SaveFolder.svelte";
  import SecondCopy from "./SecondCopy.svelte";
  import SimilarPhotos from "./SimilarPhotos.svelte";
  import CloudSettings from "./CloudSettings.svelte";
  import HistoryPanel from "./HistoryPanel.svelte";
  import HistorySearch from "./HistorySearch.svelte";
  import BillingPanel from "./BillingPanel.svelte";
  import GeneralSettings from "./GeneralSettings.svelte";
  import ConnectedApps from "./ConnectedApps.svelte";
  import * as Tabs from "$lib/components/ui/tabs/index.js";
  import FeedbackPanel from "./FeedbackPanel.svelte";
  import SectionHead from "./SectionHead.svelte";
  import LandingPath from "./LandingPath.svelte";
  import { landing, modeOf } from "$lib/filing.js";
  import Folder from "@lucide/svelte/icons/folder";
  import HardDrive from "@lucide/svelte/icons/hard-drive";
  import FolderTree from "@lucide/svelte/icons/folder-tree";
  import ShieldCheck from "@lucide/svelte/icons/shield-check";
  import Bell from "@lucide/svelte/icons/bell";
  import Info from "@lucide/svelte/icons/info";
  import { Button } from "$lib/components/ui/button/index.js";

  /** Settings tab, in eight groups (GROUPS). `busy` locks the folder and filing choices while a copy runs. */
  let { busy = false, onShowGuide, onShowLicences } = $props();

  // The page's groups, in order: the jump bar and the headings read this.
  const GROUPS = [
    { id: "settings-general", label: "General" },
    { id: "settings-notifications", label: "Notifications" },
    { id: "settings-where", label: "Where copies go" },
    { id: "settings-cloud", label: "Cloud backup" },
    { id: "settings-apps", label: "Connected apps" },
    { id: "settings-billing", label: "Billing" },
    { id: "settings-storage", label: "Storage" },
    { id: "settings-about", label: "About" },
  ];
  // Scroll, don't navigate: the window has no routes, and a #hash would stay behind.
  function jump(e, id) {
    e.preventDefault();
    document.getElementById(id)?.scrollIntoView({ behavior: matchMedia("(prefers-reduced-motion: reduce)").matches ? "auto" : "smooth", block: "start" });
  }

  let settings = $state(null);
  // What the plan buys, for the paid-feature lock badges. null until loaded.
  let plan = $state(null);
  const verifyLocked = $derived(plan ? !plan.features?.verify : false);
  const mode = $derived(modeOf(settings));

  // Two independent switches compose into the engine's four sort modes.
  const byDay = $derived(mode === "by_date" || mode === "by_date_and_quality");
  const byQuality = $derived(mode === "by_quality" || mode === "by_date_and_quality");
  const modeFor = (day, quality) =>
    day && quality ? "by_date_and_quality" : day ? "by_date" : quality ? "by_quality" : "flat";

  // Shown live so the choice is concrete (the same answer as the save dialog's).
  const preview = $derived(landing(settings?.display, mode));

  async function load() {
    if (!inTauri) return;
    try {
      settings = await api.settings();
    } catch (e) {
      toast.error(e.message);
    }
    try {
      plan = await api.planState();
    } catch {
      /* the switch just stays unlocked if the plan can't be read */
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

  // The three ways to set where copies go, shown one at a time.
  let where = $state("folder");

  async function setNotify(on) {
    if (!settings) return;
    const before = settings;
    settings = { ...settings, notifications: on };
    try {
      settings = await api.setNotifications(on);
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

  {@render group("settings-general")}
  <GeneralSettings {settings} onchange={(next) => (settings = next)} />

  {@render group("settings-notifications")}
  <section class="rounded-2xl border bg-card p-5 shadow-sm">
    <SectionHead icon={Bell} title="Allow notifications" id="notify-label" helpId="notify-help">
      A notification when a copy finishes or stops, so the window can stay in the background.
      {#snippet aside()}
        <Switch aria-labelledby="notify-label" aria-describedby="notify-help" checked={settings?.notifications !== false} disabled={!settings} onCheckedChange={setNotify} />
      {/snippet}
    </SectionHead>
  </section>

  {@render group("settings-where")}
  <section class="rounded-2xl border bg-card p-5 shadow-sm">
    <Tabs.Root bind:value={where} class="gap-4">
      <Tabs.List class="h-auto! w-full rounded-2xl border bg-background p-1" aria-label="Where copies go">
        {#each [["folder", Folder, "Save folder"], ["second", HardDrive, "Second copy"], ["filing", FolderTree, "Copy by the folders"]] as [value, Icon, label] (value)}
          <Tabs.Trigger {value} class="h-auto flex-col gap-1 rounded-xl px-2 py-2.5 text-[13px] data-active:bg-primary data-active:text-primary-foreground dark:data-active:border-transparent dark:data-active:bg-primary dark:data-active:text-primary-foreground">
            <Icon class="size-4" />{label}
          </Tabs.Trigger>
        {/each}
      </Tabs.List>

      <Tabs.Content value="folder">
        <SectionHead icon={Folder} title="Save folder">Copies land here. A clip with a name already in the folder is never overwritten; the new one gets -1, -2 …</SectionHead>
        <div class="mt-4"><SaveFolder disabled={busy} /></div>
        <div class="mt-4"><SimilarPhotos disabled={busy} /></div>
      </Tabs.Content>

      <Tabs.Content value="second">
        <SectionHead icon={HardDrive} title="Second copy">Also copy each clip to another drive, such as a shuttle SSD or a NAS. It's copied from this computer, not the camera, so it costs no camera battery.</SectionHead>
        <div class="mt-4"><SecondCopy disabled={busy} /></div>
      </Tabs.Content>

      <Tabs.Content value="filing">
        <SectionHead icon={FolderTree} title="Copy by the folders">Applies to the next copy; clips already saved stay where they are.</SectionHead>
        <div class="mt-4 grid gap-1">
          <div class="flex items-start justify-between gap-4 rounded-xl px-3 py-2.5">
            <div class="min-w-0">
              <div class="text-[14px] font-medium" id="day-label">A folder for each day</div>
              <div class="text-[12.5px] text-muted-foreground" id="day-help">The day the clip was shot, from its filename or the camera's own clock. Clips with neither skip this folder.</div>
            </div>
            <Switch class="mt-1" aria-labelledby="day-label" aria-describedby="day-help" checked={byDay} disabled={!settings || busy} onCheckedChange={(on) => choose(modeFor(on, byQuality))} />
          </div>
          <div class="flex items-start justify-between gap-4 rounded-xl px-3 py-2.5">
            <div class="min-w-0">
              <div class="text-[14px] font-medium" id="quality-label">A folder for each quality</div>
              <div class="text-[12.5px] text-muted-foreground" id="quality-help">Resolution, frame rate and orientation, like 4K 60fps Landscape. Slow motion gets its own.</div>
            </div>
            <Switch class="mt-1" aria-labelledby="quality-label" aria-describedby="quality-help" checked={byQuality} disabled={!settings || busy} onCheckedChange={(on) => choose(modeFor(byDay, on))} />
          </div>
        </div>
        <!-- What the two switches add up to, so the choice needs no explaining. -->
        <LandingPath parts={preview} class="mt-3" />
      </Tabs.Content>
    </Tabs.Root>
  </section>

  <section class="rounded-2xl border bg-card p-5 shadow-sm">
    <SectionHead icon={ShieldCheck} title="Check each copy" id="verify-label" helpId="verify-help">
      Reads every saved clip back and compares it with what the camera sent, so a damaged copy is fetched again. Adds about a second per GB.
      {#if verifyLocked}A paid-plan feature. On the free plan copies are saved without the extra read-back.{:else if settings?.verify_copies}Checked clips are marked Verified; a clip that resumed part-way is saved but can't be checked.{/if}
      {#snippet aside()}
        {#if verifyLocked}
          <Badge variant="muted"><Lock class="mr-1 size-3" />Paid plans</Badge>
        {:else}
          <Switch
            aria-labelledby="verify-label"
            aria-describedby="verify-help"
            checked={settings?.verify_copies !== false}
            disabled={!settings || busy}
            onCheckedChange={setVerify}
          />
        {/if}
      {/snippet}
    </SectionHead>
  </section>

  {@render group("settings-cloud")}
  <CloudSettings />

  {@render group("settings-apps")}
  <ConnectedApps disabled={busy} />

  {@render group("settings-billing")}
  <BillingPanel />

  {@render group("settings-storage")}
  <HistorySearch />
  <HistoryPanel />

  {@render group("settings-about")}
  <FeedbackPanel />

  <section class="rounded-2xl border bg-card p-5 shadow-sm">
    <SectionHead icon={Info} title="Help and licences">The short tour of the start screen, and the open-source libraries Offload is built on.</SectionHead>
    <div class="mt-3 flex flex-wrap gap-2">
      <Button variant="outline" size="sm" onclick={() => onShowGuide?.()}>Show the guide again</Button>
      <Button variant="outline" size="sm" onclick={() => onShowLicences?.()}>Open-source licences</Button>
    </div>
  </section>

  {#if busy}
    <p class="text-center text-[12.5px] text-muted-foreground" role="status">A copy is running. Folder, filing and checking can change once it finishes.</p>
  {/if}
</div>
