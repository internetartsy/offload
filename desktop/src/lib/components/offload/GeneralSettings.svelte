<script>
  import { toast } from "svelte-sonner";
  import User from "@lucide/svelte/icons/user";
  import LogIn from "@lucide/svelte/icons/log-in";
  import ChartBar from "@lucide/svelte/icons/chart-no-axes-column";
  import Keyboard from "@lucide/svelte/icons/keyboard";
  import Wifi from "@lucide/svelte/icons/wifi";
  import { Switch } from "$lib/components/ui/switch/index.js";
  import { Button } from "$lib/components/ui/button/index.js";
  import { api, inTauri } from "$lib/native.js";
  import { platform, os } from "$lib/platform.js";
  import { PRIVACY_URL } from "$lib/plans.js";
  import { EVENTS } from "$lib/usage.js";
  import SectionHead from "./SectionHead.svelte";

  /**
   * Settings → General: the person's name, open at login, the find-my-camera
   * key and the usage-data
   * opt-in (off until turned on).
   * `settings` is the engine's settings view; `onchange` gets the new one.
   */
  let { settings, onchange } = $props();

  let name = $state("");
  let nameLoaded = false;
  $effect(() => {
    if (settings && !nameLoaded) {
      nameLoaded = true;
      name = settings.name || "";
    }
  });

  async function save(call, ...args) {
    try {
      onchange?.(await call(...args));
    } catch (e) {
      toast.error(e.message);
    }
  }

  async function saveName() {
    if ((settings?.name || "") === name.trim()) return;
    await save(api.setName, name);
    toast.success(name.trim() ? "Name saved." : "Name cleared.");
  }

  // Open at login: desktop only, and off until the person turns it on.
  const desktop = platform !== "ipad" && platform !== "android";
  let atLogin = $state(null);
  async function loadLogin() {
    if (!inTauri || !desktop) return;
    try {
      atLogin = await api.launchAtLogin();
    } catch (e) {
      toast.error(e.message);
    }
  }
  loadLogin();

  async function setLogin(on) {
    const before = atLogin;
    atLogin = on;
    try {
      atLogin = await api.setLaunchAtLogin(on);
    } catch (e) {
      atLogin = before;
      toast.error(e.message);
    }
  }

  // The find-my-camera key, shown the way this computer writes it.
  const findKey = os === "macos" ? "⌘ ⇧ O" : "Ctrl + Shift + O";

  async function privacy() {
    try {
      await api.openUrl(PRIVACY_URL);
    } catch (e) {
      toast.error(e.message);
    }
  }
</script>

<section class="rounded-2xl border bg-card p-5 shadow-sm">
  <SectionHead icon={User} title="Your name">Shown on this computer only, so Offload can greet you.</SectionHead>
  <form class="mt-3 flex flex-wrap gap-2" onsubmit={(e) => { e.preventDefault(); saveName(); }}>
    <label class="sr-only" for="settings-name">Your name</label>
    <input id="settings-name" class="cloud-input min-w-0 flex-1" bind:value={name} maxlength="60" placeholder="Your name" autocomplete="name" disabled={!settings} />
    <Button size="sm" variant="outline" type="submit" disabled={!settings}>Save</Button>
  </form>
</section>

{#if desktop}
  <section class="rounded-2xl border bg-card p-5 shadow-sm">
    <SectionHead icon={LogIn} title="Open at login" id="login-label" helpId="login-help">
      Offload opens when you log in, ready for the next camera.
      {#snippet aside()}
        <Switch aria-labelledby="login-label" aria-describedby="login-help" checked={atLogin === true} disabled={atLogin === null} onCheckedChange={setLogin} />
      {/snippet}
    </SectionHead>
  </section>

  <section class="rounded-2xl border bg-card p-5 shadow-sm">
    <SectionHead icon={Keyboard} title="Find my camera key" id="findkey-label" helpId="findkey-help">
      Press <kbd class="rounded border px-1 font-mono text-[12px]">{findKey}</kbd> anywhere to bring Offload forward and look for your camera. Off until you turn it on.
      {#snippet aside()}
        <Switch aria-labelledby="findkey-label" aria-describedby="findkey-help" checked={settings?.find_shortcut === true} disabled={!settings} onCheckedChange={(on) => save(api.setFindShortcut, on)} />
      {/snippet}
    </SectionHead>
  </section>
{/if}

{#if os === "macos"}
  <section class="rounded-2xl border bg-card p-5 shadow-sm">
    <SectionHead icon={Wifi} title="Faster Wi-Fi" id="awdl-label" helpId="awdl-help">
      Pauses AirDrop and Handoff while a card copies, so they stop interrupting the camera's Wi-Fi. Your Mac asks for an administrator password at the start of each copy. Off until you turn it on; not yet measured with a camera.
      {#snippet aside()}
        <Switch aria-labelledby="awdl-label" aria-describedby="awdl-help" checked={settings?.pause_awdl === true} disabled={!settings} onCheckedChange={(on) => save(api.setPauseAwdl, on)} />
      {/snippet}
    </SectionHead>
  </section>
{/if}

<section class="rounded-2xl border bg-card p-5 shadow-sm">
  <SectionHead icon={ChartBar} title="Help us improve" id="usage-label" helpId="usage-help">
    Share usage data: let Offload learn from your experience. Off until you turn it on.
    {#snippet aside()}
      <Switch aria-labelledby="usage-label" aria-describedby="usage-help" checked={settings?.share_usage === true} disabled={!settings} onCheckedChange={(on) => save(api.setShareUsage, on)} />
    {/snippet}
  </SectionHead>
  <p class="mt-3 text-[12.5px] text-muted-foreground">
    Sent: {EVENTS.length} events (the app opening, and a copy finishing or failing), with the app version and the kind of computer. Never your clips, file names, cameras or name.
  </p>
  <Button class="mt-2 px-0" variant="link" size="sm" onclick={privacy}>Privacy policy</Button>
</section>

