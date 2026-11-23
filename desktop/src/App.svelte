<script>
  // Offload's screens. Talks to the Rust engine only through $lib/native.js.
  import { ModeWatcher } from "mode-watcher";
  import { toast } from "svelte-sonner";
  import { Toaster } from "$lib/components/ui/sonner/index.js";
  import { api, appVersion, followOffload, inTauri, OUTSIDE_APP } from "$lib/native.js";
  import AppHeader from "$lib/components/offload/AppHeader.svelte";
  import CameraPicker from "$lib/components/offload/CameraPicker.svelte";
  import OffloadView from "$lib/components/offload/OffloadView.svelte";
  import SaveDialog from "$lib/components/offload/SaveDialog.svelte";
  import SettingsDialog from "$lib/components/offload/SettingsDialog.svelte";
  import FeedbackDialog from "$lib/components/offload/FeedbackDialog.svelte";
  import UpdateBanner from "$lib/components/offload/UpdateBanner.svelte";
  import { checkForUpdate } from "$lib/updates.js";

  const TERMINAL = new Set(["done", "error", "cancelled"]);

  let version = $state("");
  let capabilities = $state(null);
  let offload = $state({ phase: "idle" });
  let dismissed = $state(false);
  let leaving = $state(false);
  let cancelling = $state(false);
  let asking = $state(null); // the camera whose save folder is being chosen
  let showSettings = $state(false);
  let showFeedback = $state(false);

  // Keyboard shortcut: Cmd+, (macOS) or Ctrl+, (Windows/Linux)
  function handleKeydown(e) {
    if ((e.metaKey || e.ctrlKey) && e.key === ",") {
      e.preventDefault();
      showSettings = !showSettings;
    }
  }

  appVersion().then((v) => (version = v)).catch(() => {});

  // Updates: checked quietly at launch and every 6 hours; by hand from the footer.
  let update = $state(null);
  let checking = $state(false);
  async function lookForUpdate(byHand = false) {
    checking = true;
    try {
      update = await checkForUpdate();
      if (byHand && !update) toast.success(`Offload ${version} is the latest version.`);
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
    } catch {
      capabilities = { bluetooth: false, bluetooth_permission: "unavailable" };
    }
  }
  refreshCapabilities();

  async function poll() {
    if (!inTauri) return;
    try {
      offload = await api.offload();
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

<!-- The window: a fixed toolbar, one scrolling content pane, a status bar. -->
<div class="relative grid h-full grid-rows-[auto_minmax(0,1fr)_auto]">
  <div class="hero-sky pointer-events-none absolute inset-x-0 top-0 h-[620px] max-h-full" aria-hidden="true"></div>
  <AppHeader {busy} onSettings={() => (showSettings = true)} />

  <main class="pane relative min-h-0">
    {#if update}<UpdateBanner {update} {busy} onLater={() => (update = null)} />{/if}
    <div class="mx-auto w-full max-w-3xl px-5 py-6 sm:py-8">
    {#if showOffload}
      <OffloadView job={offload} onCancel={cancel} onBack={back} onReset={() => (dismissed = true)} {cancelling} />
    {:else}
      {#if leaving && busy}
        <div class="mb-4 text-center text-[13px] text-white/85" role="status">Stopping the last connection…</div>
      {/if}
      {#if !inTauri}
        <div class="mb-6 rounded-xl border border-amber-200 bg-amber-50 p-4 text-center text-[13px] text-amber-900" role="alert">{OUTSIDE_APP}</div>
      {/if}
      <CameraPicker {capabilities} onConnect={(cam) => (asking = cam)} onScanned={refreshCapabilities} {busy} />
    {/if}
    </div>
  </main>

  {#if asking}
    <SaveDialog camera={asking} onConfirm={() => start(asking)} onCancel={() => (asking = null)} />
  {/if}

  {#if showSettings}
    <SettingsDialog {capabilities} {version} onClose={() => (showSettings = false)} onOpenFeedback={() => { showSettings = false; showFeedback = true; }} />
  {/if}

  {#if showFeedback}
    <FeedbackDialog {capabilities} {version} onClose={() => (showFeedback = false)} />
  {/if}

  <footer class="relative flex items-center gap-2 border-t bg-background/85 px-4 py-1.5 text-[11.5px] text-muted-foreground backdrop-blur" data-tauri-drag-region>
    <span class="min-w-0 flex-1 truncate" data-tauri-drag-region>copy only. your camera's clips stay untouched ✌️</span>
    <button class="shrink-0 underline-offset-2 hover:text-foreground hover:underline" onclick={() => (showFeedback = true)}>
      Feedback
    </button>
    <span>•</span>
    <button title={version ? `Offload ${version}` : undefined} class="shrink-0 underline-offset-2 hover:text-foreground hover:underline disabled:opacity-60" disabled={checking || !inTauri} onclick={() => lookForUpdate(true)}>
      {checking ? "Checking…" : "Check for updates"}
    </button>
  </footer>
</div>
