<script>
  import { mode, setMode, userPrefersMode } from "mode-watcher";
  import Moon from "@lucide/svelte/icons/moon";
  import Sun from "@lucide/svelte/icons/sun";
  import SunMoon from "@lucide/svelte/icons/sun-moon";
  import Power from "@lucide/svelte/icons/power";
  import { toast } from "svelte-sonner";
  import { Button } from "$lib/components/ui/button/index.js";
  import { api } from "$lib/native.js";

  /** The floating pill: logo, appearance, quit. Doubles as the window's drag area. */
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

<header class="sticky top-3 z-20 px-4" data-tauri-drag-region>
  <div
    class="mx-auto flex h-14 max-w-3xl items-center gap-1 rounded-[18px] bg-white/90 px-3 shadow-[0_1px_0_rgb(0_0_0/0.06),0_12px_32px_-14px_rgb(0_0_0/0.3)] backdrop-blur dark:bg-neutral-900/90"
    data-tauri-drag-region
  >
    <div class="flex items-center gap-2.5 pl-1" data-tauri-drag-region>
      <span class="relative size-7 rounded-lg bg-primary" aria-hidden="true">
        <span class="absolute right-1.5 top-1.5 size-2 rounded-full bg-rec"></span>
      </span>
      <span class="text-[16px] font-semibold tracking-tight">Offload</span>
    </div>
    <div class="flex-1 self-stretch" data-tauri-drag-region></div>
    <Button variant="ghost" size="icon" aria-label={LABEL[choice]} title={LABEL[choice]} onclick={cycle}>
      {#if choice === "light"}<Sun />{:else if choice === "dark"}<Moon />{:else}<SunMoon />{/if}
    </Button>
    <Button
      variant="ghost"
      size="icon"
      aria-label="Quit Offload"
      title="Quit Offload"
      class={armed ? "text-rec" : ""}
      onclick={quit}
    >
      <Power />
    </Button>
  </div>
</header>
