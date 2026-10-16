<script>
  import { mode, setMode, userPrefersMode } from "mode-watcher";
  import Moon from "@lucide/svelte/icons/moon";
  import Sun from "@lucide/svelte/icons/sun";
  import SunMoon from "@lucide/svelte/icons/sun-moon";
  import Power from "@lucide/svelte/icons/power";
  import { toast } from "svelte-sonner";
  import { Button } from "$lib/components/ui/button/index.js";
  import { api } from "$lib/native.js";

  /** The window toolbar: logo, appearance, quit. Doubles as the window's drag area. */
  let { busy = false } = $props();

  // Automatic (follows the computer: light by day, dark at night when it's
  // set to Auto) → Light → Dark → Automatic.
  const NEXT = { system: "light", light: "dark", dark: "system" };
  const LABEL = {
    system: "Appearance: automatic, matches day and night",
    light: "Appearance: always light",
    dark: "Appearance: always dark",
  };
  const choice = $derived(userPrefersMode.current || "system");

  function cycle() {
    const next = NEXT[choice] || "system";
    setMode(next);
    toast(next === "system" ? "Appearance: automatic" : next === "light" ? "Appearance: light" : "Appearance: dark", { duration: 1500 });
  }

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
<header class="relative z-20 flex h-[52px] items-center gap-1 border-b border-black/5 bg-background/75 pl-[84px] pr-3 backdrop-blur-xl dark:border-white/10" data-tauri-drag-region>
  <div class="flex items-center gap-2" data-tauri-drag-region>
    <span class="relative size-6 rounded-md bg-primary" aria-hidden="true">
      <span class="absolute right-1 top-1 size-1.5 rounded-full bg-rec"></span>
    </span>
    <span class="text-[14px] font-semibold tracking-tight" data-tauri-drag-region>Offload</span>
  </div>
  <div class="flex-1 self-stretch" data-tauri-drag-region></div>
  <Button variant="ghost" size="icon" class="size-8" aria-label={LABEL[choice]} title={LABEL[choice]} onclick={cycle}>
    {#if choice === "light"}<Sun />{:else if choice === "dark"}<Moon />{:else}<SunMoon />{/if}
  </Button>
  <Button variant="ghost" size="icon" class={["size-8", armed && "text-rec"]} aria-label="Quit Offload" title="Quit Offload" onclick={quit}>
    <Power />
  </Button>
</header>
