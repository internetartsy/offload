<script>
  import SettingsIcon from "@lucide/svelte/icons/settings";
  import * as Popover from "$lib/components/ui/popover/index.js";
  import { Switch } from "$lib/components/ui/switch/index.js";
  import { Badge } from "$lib/components/ui/badge/index.js";
  import { buttonVariants } from "$lib/components/ui/button/index.js";

  /** Gear menu: the phone beta switch and the version. */
  let { phoneEnabled = false, onPhoneChange, busy = false, version = "", phoneAvailable = true } = $props();
  let error = $state(null);
  let saving = $state(false);

  async function change(next) {
    saving = true;
    error = null;
    try {
      await onPhoneChange(next);
    } catch (e) {
      error = e.message;
    } finally {
      saving = false;
    }
  }
</script>

<Popover.Root>
  <Popover.Trigger class={buttonVariants({ variant: "ghost", size: "icon" })} aria-label="Settings">
    <SettingsIcon />
  </Popover.Trigger>
  <Popover.Content align="end" class="w-80 rounded-2xl p-4">
    <div class="text-[11px] font-medium uppercase tracking-wide text-muted-foreground">Beta</div>
    <label class="mt-2 flex cursor-pointer items-start gap-3">
      <span class="min-w-0 flex-1">
        <span class="flex items-center gap-2 text-[14px] font-medium">Receive from phone <Badge variant="warning">Beta</Badge></span>
        <span class="mt-0.5 block text-[12.5px] leading-snug text-muted-foreground">
          Phones on the same Wi-Fi can send clips to your save folder. Internal testing; off by default.
        </span>
      </span>
      <Switch
        checked={phoneEnabled}
        onCheckedChange={change}
        disabled={busy || saving || !phoneAvailable}
        aria-label="Receive from phone"
        class="mt-1"
      />
    </label>
    {#if !phoneAvailable}
      <p class="mt-2 text-[12px] text-muted-foreground">Not in this version yet; it's still in the Python app's beta.</p>
    {:else if busy}<p class="mt-2 text-[12px] text-muted-foreground">Finish the current copy to change this.</p>{/if}
    {#if error}<p class="mt-2 text-[12px] text-rec" role="alert">{error}</p>{/if}
    {#if version}
      <p class="mt-3 border-t pt-3 text-[12px] tabular-nums text-muted-foreground">Offload {version}</p>
    {/if}
  </Popover.Content>
</Popover.Root>
