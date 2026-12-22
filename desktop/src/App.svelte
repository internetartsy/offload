<script>
  // Offload's screens. Talks to the Rust engine only through $lib/native.js.
  import { tick } from "svelte";
  import { ModeWatcher } from "mode-watcher";
  import { toast } from "svelte-sonner";
  import { Toaster } from "$lib/components/ui/sonner/index.js";
  import { api, appVersion, followFindKey, followOffload, inTauri, OUTSIDE_APP } from "$lib/native.js";
  import AppHeader from "$lib/components/offload/AppHeader.svelte";
  import LoginScreen from "$lib/components/offload/LoginScreen.svelte";
  import CameraPicker from "$lib/components/offload/CameraPicker.svelte";
  import OffloadView from "$lib/components/offload/OffloadView.svelte";
  import SaveDialog from "$lib/components/offload/SaveDialog.svelte";
  import SettingsPanel from "$lib/components/offload/SettingsPanel.svelte";
  import FeedbackDialog from "$lib/components/offload/FeedbackDialog.svelte";
  import UpdateBanner from "$lib/components/offload/UpdateBanner.svelte";
  import LicensesDialog from "$lib/components/offload/LicensesDialog.svelte";
  import { guideSeen, startGuide } from "$lib/guide.js";
  import { checkForUpdate } from "$lib/updates.js";
  import { viewport } from "$lib/layout.svelte.js";
  import { track } from "$lib/usage.js";
  import { os } from "$lib/platform.js";

  const TERMINAL = new Set(["done", "error", "cancelled"]);

  let version = $state("");
  let capabilities = $state(null);
  let offload = $state({ phase: "idle" });
  let dismissed = $state(false);
  let leaving = $state(false);
  let cancelling = $state(false);
  let asking = $state(null); // the camera whose save folder is being chosen
  let tab = $state("transfer"); // "transfer" | "settings"
  let showFeedback = $state(false);
  let showLicences = $state(false);
  let showPalette = $state(false);

  // Sign-in gate. `account` is null until the first read, so the window never
  // flashes before we know whether to show it. Gated only when the engine says
  // `require_login` and nobody is signed in; outside the app it stays open.
  let account = $state(null);
  async function refreshAccount() {
    if (!inTauri) {
      account = { require_login: false, signed_in: false };
      return;
    }
    try {
      account = await api.accountState();
    } catch {
      account = { require_login: false, signed_in: false };
    }
  }
  refreshAccount();
  const locked = $derived(!!account?.require_login && !account?.signed_in);

  // The find-my-camera key and the menu bar's "Find my camera" can arrive
  // while Settings is showing: the search is on the Transfer screen.
  $effect(() => {
    const stop = followFindKey(() => (tab = "transfer"));
    return () => stop.then((f) => f());
  });

  // Cmd+, (macOS) or Ctrl+, (Windows/Linux) flips to the Settings tab and back;
  // Cmd+K or Ctrl+K opens the command palette.
  function handleKeydown(e) {
    if ((e.metaKey || e.ctrlKey) && e.key === ",") {
      e.preventDefault();
      tab = tab === "settings" ? "transfer" : "settings";
    } else if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "k") {
      e.preventDefault();
      showPalette = true;
    }
  }

  // The command palette's pick (ids from $lib/commands.js).
  async function runCommand(id) {
    if (id.startsWith("settings-") || id === "find-clip") {
      tab = "settings";
      await tick();
      const target = document.getElementById(id === "find-clip" ? "settings-storage" : id);
      target?.scrollIntoView({ block: "start" });
      if (id === "find-clip") document.getElementById("history-query")?.focus();
      return;
    }
    if (id === "tab-transfer" || id === "find-camera") {
      tab = "transfer";
      await tick();
      if (id === "find-camera") window.dispatchEvent(new CustomEvent("offload:find-camera"));
      return;
    }
    if (id === "updates") lookForUpdate(true);
    else if (id === "feedback") showFeedback = true;
    else if (id === "licences") showLicences = true;
    else if (id === "guide") showGuide();
  }


  // Usage data: only when the person turned it on in Settings → General, and
  // only the three events in $lib/usage.js. Read fresh each time, so turning
  // it off stops the next event.
  async function usage(name) {
    if (!inTauri) return;
    try {
      const { share_usage } = await api.settings();
      await track(name, { enabled: share_usage === true, version, os });
    } catch {
      // never in the person's way
    }
  }
  appVersion()
    .then((v) => {
      version = v;
      usage("app_opened");
    })
    .catch(() => {});
  let lastPhase = "idle";
  $effect(() => {
    const phase = offload.phase;
    if (phase !== lastPhase && (phase === "done" || phase === "error")) usage(phase === "done" ? "copy_finished" : "copy_failed");
    if (phase !== lastPhase && phase === "done") celebrate(/** @type {any} */ (offload).totals);
    lastPhase = phase;
  });

  // A short burst of confetti when a card is done with every clip copied.
  // Never with reduced motion, never for a copy that had nothing new or had
  // problems, and loaded only then, so it costs the first screen nothing.
  async function celebrate(totals) {
    if (!(totals?.copied > 0) || totals?.failed > 0) return;
    if (matchMedia("(prefers-reduced-motion: reduce)").matches) return;
    try {
      const { default: confetti } = await import("canvas-confetti");
      // No worker: the window's CSP allows no blob: workers.
      const burst = confetti.create(undefined, { resize: true, useWorker: false, disableForReducedMotion: true });
      await burst({ particleCount: 90, spread: 70, startVelocity: 38, origin: { y: 0.7 } });
      burst.reset();
    } catch {
      // a nicety: never in the way of the result
    }
  }

  // Updates: checked quietly at launch and every 6 hours; by hand from the footer.
  let update = $state(null);
  let checking = $state(false);
  async function lookForUpdate(byHand = false) {
    checking = true;
    try {
      update = await checkForUpdate();
      if (byHand && !update) toast.success("Offload is up to date.");
    } catch (e) {
      if (byHand) toast.error("Couldn't check for updates. Check the internet connection and try again.");
    } finally {
      checking = false;
    }
  }
  lookForUpdate();
  setInterval(() => lookForUpdate(), 6 * 60 * 60 * 1000);
  async function refreshCapabilities() {
    try {
      capabilities = await api.capabilities();
    } catch (e) {
      // Carry the reason through: the picker only shows the "unavailable"
      // panel when there is a reason to show, so without it the person saw
      // nothing at all.
      capabilities = {
        bluetooth: false,
        bluetooth_permission: "unavailable",
        bluetooth_unknown: true,
        bluetooth_reason: `Couldn't check Bluetooth: ${e?.message ?? e}`,
      };
    }
  }
  refreshCapabilities();

  // A poll can now start from the engine's change event as well as the
  // timer, so two can overlap: never let an older answer overwrite a newer one.
  let pollsAsked = 0;
  let pollShown = 0;
  async function poll() {
    if (!inTauri) return;
    const asked = ++pollsAsked;
    try {
      const next = await api.offload();
      if (asked < pollShown) return;
      pollShown = asked;
      offload = next;
    } catch (e) {
      toast.error(e.message);
    }
  }
  poll();

  // The engine sends each change of a running job (no polling); `poll` is
  // only for the first read and right after our own commands.
  $effect(() => {
    let stop = () => {};
    let gone = false;
    followOffload((snapshot) => (offload = snapshot)).then((unlisten) => {
      if (gone) unlisten();
      else stop = unlisten;
    });
    return () => {
      gone = true;
      stop();
    };
  });

  const busy = $derived(offload.phase !== "idle" && !TERMINAL.has(offload.phase));
  const showOffload = $derived(offload.phase !== "idle" && !leaving && !(dismissed && TERMINAL.has(offload.phase)));

  // First-run guide: once, on the first launch, when the start screen is up.
  // Settings has "Show the guide again".
  let guiding = false;
  async function showGuide() {
    if (guiding) return;
    guiding = true;
    tab = "transfer";
    await tick();
    try {
      await startGuide();
    } catch {
      // the guide is a nicety: if it can't load, the app carries on as it is
    } finally {
      guiding = false;
    }
  }
  let guideOffered = false;
  $effect(() => {
    if (guideOffered || showOffload || tab !== "transfer" || guideSeen()) return;
    guideOffered = true;
    setTimeout(showGuide, 600); // after the start screen's entrance
  });

  async function start(cam) {
    dismissed = false;
    leaving = false;
    asking = null;
    try {
      offload = await api.start({ id: cam.id, name: cam.name, model: cam.model });
    } catch (e) {
      toast.error(e.message);
    }
  }

  async function cancel() {
    cancelling = true;
    try {
      await api.cancel();
      await poll();
    } catch (e) {
      toast.error(e.message);
    } finally {
      cancelling = false;
    }
  }

  // Back from a connect step: show the camera list at once; the job winds down behind it.
  async function back() {
    leaving = true;
    try {
      await api.cancel();
    } catch {
      /* already finished */
    }
    poll();
  }
</script>

<svelte:window onkeydown={handleKeydown} />
<ModeWatcher />
<Toaster position="bottom-center" offset={48} />

{#if account === null}
  <!-- Resolving sign-in state: blank, so the window never flashes before the gate. -->
  <div class="h-full" data-tauri-drag-region></div>
{:else if locked}
  <LoginScreen onSignedIn={refreshAccount} />
{:else}
<!-- The window: a fixed toolbar, one scrolling content pane, a status bar. -->
<div class="relative grid h-full grid-cols-[minmax(0,1fr)] grid-rows-[auto_minmax(0,1fr)_auto]">
  <!-- The hero's light is the Transfer screen's; Settings keeps a plain surface. -->
  {#if tab === "transfer"}
    <!-- -z-10: the wash is the bottom layer. Above it the stills keep their own
         colour; anything that lights them would read as a dull photo. -->
    <div class="hero-sky pointer-events-none absolute inset-0 -z-10" aria-hidden="true"></div>
  {/if}
  <AppHeader {busy} bind:tab onFeedback={() => (showFeedback = true)} />

  <main class="pane relative min-h-0 min-w-0">
    {#if update}<UpdateBanner {update} {busy} onLater={() => (update = null)} />{/if}
    {#if tab === "settings"}
      <div class="safe-x mx-auto w-full py-6 sm:py-8" style="--gutter: 1.25rem; max-width: {viewport.columnMax}px">
        <SettingsPanel {busy} onShowGuide={showGuide} onShowLicences={() => (showLicences = true)} />
      </div>
    {/if}
    <!-- Hidden, not removed, on the Settings tab so a running copy's screen keeps its place. -->
    <div class="safe-x mx-auto w-full py-6 sm:py-8" style="--gutter: 1.25rem; max-width: {viewport.columnMax}px" id="panel-transfer" role="tabpanel" aria-labelledby="tab-transfer" hidden={tab !== "transfer"}>
    {#if showOffload}
      <OffloadView job={offload} onCancel={cancel} onBack={back} onReset={() => (dismissed = true)} {cancelling} />
    {:else}
      {#if leaving && busy}
        <div class="mb-4 text-center text-[13px] text-muted-foreground" role="status">Stopping the last connection…</div>
      {/if}
      {#if !inTauri}
        <div class="mb-6 rounded-xl border border-amber-200 bg-amber-50 p-4 text-center text-[13px] text-amber-900 dark:border-amber-500/20 dark:bg-amber-500/5 dark:text-amber-200" role="alert">{OUTSIDE_APP}</div>
      {/if}
      <CameraPicker {capabilities} onConnect={(cam) => (asking = cam)} onScanned={refreshCapabilities} {busy} />
    {/if}
    </div>
  </main>

  {#if asking}
    <SaveDialog camera={asking} onConfirm={() => start(asking)} onCancel={() => (asking = null)} />
  {/if}

  {#if showLicences}
    <LicensesDialog onClose={() => (showLicences = false)} />
  {/if}

  {#if showPalette}
    {#await import("$lib/components/offload/CommandPalette.svelte") then { default: CommandPalette }}
      <CommandPalette {busy} onRun={runCommand} onClose={() => (showPalette = false)} />
    {/await}
  {/if}

  {#if showFeedback}
    <FeedbackDialog {capabilities} {version} onClose={() => (showFeedback = false)} />
  {/if}

  <footer class="safe-x safe-bottom relative flex items-center gap-2 border-t bg-background/85 py-1.5 text-[11.5px] text-muted-foreground backdrop-blur" style="--gutter: 1rem; --gutter-b: 0.375rem" data-tauri-drag-region>
    <span class="min-w-0 flex-1 truncate" data-tauri-drag-region>Copy only: your camera's clips stay untouched.</span>
    <button class="shrink-0 underline-offset-2 hover:text-foreground hover:underline" onclick={() => (showPalette = true)} title="Search actions and settings">
      Search <kbd class="font-sans">{os === "macos" ? "⌘K" : "Ctrl+K"}</kbd>
    </button>
    <span>•</span>
    <button class="shrink-0 underline-offset-2 hover:text-foreground hover:underline" data-guide="feedback" onclick={() => (showFeedback = true)}>
      Feedback
    </button>
    <span>•</span>
    <button class="shrink-0 underline-offset-2 hover:text-foreground hover:underline" onclick={() => (showLicences = true)}>
      Licences
    </button>
    <span>•</span>
    <button class="shrink-0 underline-offset-2 hover:text-foreground hover:underline disabled:opacity-60" disabled={checking || !inTauri} onclick={() => lookForUpdate(true)}>
      {checking ? "Checking…" : "Check for updates"}
    </button>
  </footer>
</div>
{/if}
