<script>
  import { platform } from "$lib/platform.js";
  import { mode } from "mode-watcher";
  import Moon from "@lucide/svelte/icons/moon";
  import Sun from "@lucide/svelte/icons/sun";
  import Settings from "@lucide/svelte/icons/settings";
  import { flipAppearance, followClock, LIGHT_FROM, DARK_FROM } from "$lib/daynight.js";
  import Power from "@lucide/svelte/icons/power";
  import { toast } from "svelte-sonner";
  import { Button } from "$lib/components/ui/button/index.js";
  import { api } from "$lib/native.js";

  /** The window toolbar: logo, appearance, quit. Doubles as the window's drag area. */
  let { busy = false, onSettings = () => {} } = $props();

  // Light by day, dark at night (07:00 / 19:00); the button flips it by hand
  // until the next change-over.
  $effect(() => followClock());
  const dark = $derived(mode.current === "dark");

  // macOS draws the window's close/minimise/zoom buttons inside this toolbar
  // (overlay title bar), so it leaves room for them; Windows and Ubuntu keep
  // their own title bar above the toolbar and need no room.
  const mac = platform === "mac";
  const label = $derived(
    `${dark ? "Dark" : "Light"} now. Switches by itself at ${String(LIGHT_FROM).padStart(2, "0")}:00 and ${DARK_FROM}:00; click to switch now.`,
  );

  // While a copy runs, the first click warns and the second (within 4 s) quits.
  let armed = $state(false);
  let disarm;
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
<header class={["relative z-20 flex h-[52px] items-center gap-1 border-b border-black/5 bg-background/75 pr-3 backdrop-blur-xl dark:border-white/10", mac ? "pl-[96px]" : "pl-4"]} data-tauri-drag-region>
  <div class="flex items-center gap-2" data-tauri-drag-region>
    <span class="relative size-6 rounded-md bg-primary" aria-hidden="true">
      <span class="absolute right-1 top-1 size-1.5 rounded-full bg-rec"></span>
    </span>
    <span class="text-[14px] font-semibold tracking-tight" data-tauri-drag-region>Offload</span>
    <span class="rounded-full bg-primary/10 px-1.5 py-0.5 text-[10px] font-mono font-medium text-primary border border-primary/20">v2.0</span>
  </div>
  <div class="flex-1 self-stretch" data-tauri-drag-region></div>
  <Button variant="ghost" size="icon" class="size-8" aria-label="Settings" title="Settings (⌘,)" onclick={onSettings}>
    <Settings class="size-4" />
  </Button>
  <Button variant="ghost" size="icon" class="size-8" aria-label={label} title={label} onclick={() => flipAppearance()}>
    {#if dark}<Moon />{:else}<Sun />{/if}
  </Button>
  <Button variant="ghost" size="icon" class={["size-8", armed && "text-rec"]} aria-label="Quit Offload" title="Quit Offload" onclick={quit}>
    <Power />
  </Button>
</header>
