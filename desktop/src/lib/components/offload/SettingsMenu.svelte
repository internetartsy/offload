<script>
  import SettingsIcon from "@lucide/svelte/icons/settings";
  import { mode, setMode, userPrefersMode } from "mode-watcher";
  import * as Popover from "$lib/components/ui/popover/index.js";
  import { Switch } from "$lib/components/ui/switch/index.js";
  import { buttonVariants } from "$lib/components/ui/button/index.js";

  /** Gear menu: appearance and the version. */
  let { version = "" } = $props();

  const automatic = $derived(userPrefersMode.current === "system");

  // On: follow the computer's light/dark appearance (which switches at sunset
  // when it's set to Auto). Off: keep whatever is showing now.
  function setAutomatic(on) {
    setMode(on ? "system" : mode.current === "dark" ? "dark" : "light");
  }
</script>

<Popover.Root>
  <Popover.Trigger class={buttonVariants({ variant: "ghost", size: "icon" })} aria-label="Settings">
    <SettingsIcon />
  </Popover.Trigger>
  <Popover.Content align="end" class="w-80 rounded-2xl p-4">
    <div class="text-[11px] font-medium uppercase tracking-wide text-muted-foreground">Appearance</div>
    <label class="mt-2 flex cursor-pointer items-start gap-3">
      <span class="min-w-0 flex-1">
        <span class="block text-[14px] font-medium">Match day and night automatically</span>
        <span class="mt-0.5 block text-[12.5px] leading-snug text-muted-foreground">
          Light by day, dark at night, following your computer's appearance. Turn off to choose with the sun and moon button.
        </span>
      </span>
      <Switch checked={automatic} onCheckedChange={setAutomatic} aria-label="Match day and night automatically" class="mt-1" />
    </label>
    {#if version}
      <p class="mt-3 border-t pt-3 text-[12px] tabular-nums text-muted-foreground">Offload {version}</p>
    {/if}
  </Popover.Content>
</Popover.Root>
