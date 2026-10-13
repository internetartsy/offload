<script>
  import { toggleMode, mode } from "mode-watcher";
  import Moon from "@lucide/svelte/icons/moon";
  import Sun from "@lucide/svelte/icons/sun";
  import { Button } from "$lib/components/ui/button/index.js";
  import SettingsMenu from "./SettingsMenu.svelte";

  /** The floating pill: logo, phone-beta flag, settings, theme. Doubles as the window's drag area. */
  let { phoneEnabled = false, onPhoneChange, busy = false, version = "", phoneAvailable = true } = $props();
</script>

<header class="sticky top-3 z-20 px-4" data-tauri-drag-region>
  <div
    class="mx-auto flex h-14 max-w-3xl items-center gap-2 rounded-[18px] bg-white/90 px-3 shadow-[0_1px_0_rgb(0_0_0/0.06),0_12px_32px_-14px_rgb(0_0_0/0.3)] backdrop-blur dark:bg-neutral-900/90"
    data-tauri-drag-region
  >
    <div class="flex items-center gap-2.5 pl-1" data-tauri-drag-region>
      <span class="relative size-7 rounded-lg bg-primary" aria-hidden="true">
        <span class="absolute right-1.5 top-1.5 size-2 rounded-full bg-rec"></span>
      </span>
      <span class="text-[16px] font-semibold tracking-tight">Offload</span>
    </div>
    {#if phoneEnabled}
      <span class="rounded-full bg-amber-50 px-2 py-0.5 text-[11px] font-medium text-amber-800 dark:bg-amber-500/10 dark:text-amber-300">
        Phone beta on
      </span>
    {/if}
    <div class="flex-1 self-stretch" data-tauri-drag-region></div>
    <SettingsMenu {phoneEnabled} {onPhoneChange} {busy} {version} {phoneAvailable} />
    <Button variant="ghost" size="icon" aria-label="Toggle dark mode" onclick={toggleMode}>
      {#if mode.current === "dark"}<Sun />{:else}<Moon />{/if}
    </Button>
  </div>
</header>
