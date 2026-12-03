<script>
  import { onDestroy } from "svelte";
  import { platform } from "$lib/platform.js";
  import { mode } from "mode-watcher";
  import Moon from "@lucide/svelte/icons/moon";
  import Sun from "@lucide/svelte/icons/sun";
  import Settings from "@lucide/svelte/icons/settings";
  import { flipAppearance, followClock, LIGHT_FROM, DARK_FROM } from "$lib/daynight.js";
  import Power from "@lucide/svelte/icons/power";
  import MessageSquare from "@lucide/svelte/icons/message-square";
  import FeedbackDialog from "./FeedbackDialog.svelte";
  import { toast } from "svelte-sonner";
  import { Button } from "$lib/components/ui/button/index.js";
  import { api } from "$lib/native.js";

  /** The window toolbar: logo, Transfer / Settings tabs, appearance, quit. Doubles as the window's drag area. */
  let { busy = false, tab = $bindable("transfer") } = $props();

  const TABS = [
    { id: "transfer", label: "Transfer" },
    { id: "settings", label: "Settings" },
  ];

  // Light by day, dark at night (07:00 / 19:00); the button flips it by hand
  // until the next change-over.
  $effect(() => followClock());
  const dark = $derived(mode.current === "dark");

  // macOS draws the window's close/minimise/zoom buttons inside this toolbar
  // (overlay title bar), so it leaves room for them; Windows and Ubuntu keep
  // their own title bar above the toolbar, and a tablet has no window
  // buttons at all, so neither needs the room. On a tablet the toolbar sits
  // under the status bar instead, which `safe-top` keeps clear of.
  const mac = platform === "mac";
  const label = $derived(
    `${dark ? "Dark" : "Light"} now. Switches by itself at ${String(LIGHT_FROM).padStart(2, "0")}:00 and ${DARK_FROM}:00; click to switch now.`,
  );

  // While a copy runs, the first click warns and the second (within 4 s) quits.
  let feedbackOpen = $state(false);
  let armed = $state(false);
  let disarm;
  onDestroy(() => clearTimeout(disarm)); // never write `armed` on a torn-down header
  async function quit() {
    if (busy && !armed) {
      armed = true;
      toast.warning("A copy is running. Click the power button again to quit; it picks up where it stopped next time.");
      clearTimeout(disarm);
      disarm = setTimeout(() => (armed = false), 4000);
      return;
    }
    try {
      await api.quit();
    } catch (e) {
      toast.error(e.message);
    }
  }
</script>

<!-- A Mac toolbar in the title bar: room on the left for the window buttons,
     drag anywhere that isn't a control. -->
<!-- The three columns are equal, so the tabs sit on the window's true centre;
     macOS's room for the window buttons is padding on the logo, not the bar.
     `safe-top` keeps the bar clear of a tablet's status bar, and min-h lets
     that inset grow the bar instead of squashing what is in it. -->
<header class="safe-top relative z-20 grid min-h-[52px] grid-cols-[1fr_auto_1fr] items-center gap-1 border-b border-black/5 bg-background/75 px-3 backdrop-blur-xl dark:border-white/10" data-tauri-drag-region>
  <div class={["flex items-center gap-2", mac ? "pl-[84px]" : "pl-1"]} data-tauri-drag-region>
    <span class="relative size-6 rounded-md bg-primary" aria-hidden="true">
      <span class="absolute right-1 top-1 size-1.5 rounded-full bg-rec"></span>
    </span>
    <span class="text-[14px] font-semibold tracking-tight" data-tauri-drag-region>Offload</span>
  </div>
  <div class="flex items-center gap-0.5 rounded-lg bg-black/[0.06] p-[3px] dark:bg-white/[0.08]" role="tablist" aria-label="Offload">
    {#each TABS as t (t.id)}
      <button
        type="button"
        role="tab"
        id={`tab-${t.id}`}
        aria-selected={tab === t.id}
        aria-controls={`panel-${t.id}`}
        class={[
          "rounded-md px-3.5 py-1 text-[13px] font-medium transition-colors outline-none focus-visible:ring-2 focus-visible:ring-ring/60",
          tab === t.id ? "bg-background text-foreground shadow-sm" : "text-muted-foreground hover:text-foreground",
        ]}
        onclick={() => (tab = t.id)}
      >
        {t.label}
      </button>
    {/each}
  </div>
  <div class="flex items-center justify-end gap-1" data-tauri-drag-region>
    <!-- Feedback is one click from every screen, including while a copy runs. -->
    <Button variant="ghost" size="icon" class="size-8" aria-label="Send feedback" title="Send feedback" onclick={() => (feedbackOpen = true)}>
      <MessageSquare />
    </Button>
    <Button variant="ghost" size="icon" class="size-8" aria-label={label} title={label} onclick={() => flipAppearance()}>
      {#if dark}<Moon />{:else}<Sun />{/if}
    </Button>
    <Button variant="ghost" size="icon" class={["size-8", armed && "text-rec"]} aria-label="Quit Offload" title="Quit Offload" onclick={quit}>
      <Power />
    </Button>
  </div>
</header>

<FeedbackDialog bind:open={feedbackOpen} />
