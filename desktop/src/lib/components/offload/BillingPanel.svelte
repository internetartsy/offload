<script>
  import CreditCard from "@lucide/svelte/icons/credit-card";
  import ExternalLink from "@lucide/svelte/icons/external-link";
  import { toast } from "svelte-sonner";
  import { Button } from "$lib/components/ui/button/index.js";
  import { Badge } from "$lib/components/ui/badge/index.js";
  import { api, followLinkKeys, inTauri } from "$lib/native.js";
  import { PRICING_URL } from "$lib/plans.js";
  import { planLines } from "$lib/billing.js";
  import SectionHead from "./SectionHead.svelte";
  import CameraList from "./CameraList.svelte";

  /**
   * Settings → Billing: which plan this computer is on, the licence key, and
   * the cameras Offload works with. No prices: they stay off the app until
   * just before launch (root CLAUDE.md, working rule 4).
   *
   * The free month and clips left come from the engine's `plan_state` when
   * this build has it (#67); without it the panel shows the licence alone.
   */
  let license = $state(null);
  let plan = $state(null);
  let code = $state("");
  let busy = $state(false);

  async function refresh() {
    if (!inTauri) return;
    try {
      license = await api.licenseState();
    } catch (e) {
      toast.error(e.message);
    }
    try {
      // Read loosely: api has planState only once #67 is in this build.
      const engine = /** @type {any} */ (api);
      plan = typeof engine.planState === "function" ? await engine.planState() : null;
    } catch {
      plan = null; // the licence line still shows
    }
  }
  refresh();

  // An offload://license?key=… link fills the key in; Activate stays the
  // person's step, so a link never turns a plan on by itself.
  $effect(() => {
    let stop = () => {};
    let gone = false;
    followLinkKeys((key) => {
      code = key;
      toast.info("License key filled in from the link. Press Activate to use it.");
    }).then((s) => (gone ? s() : (stop = s)));
    return () => {
      gone = true;
      stop();
    };
  });

  async function activate() {
    busy = true;
    try {
      const r = await api.licenseActivate(code);
      if (r?.active) {
        code = "";
        toast.success(`Your plan is active until ${r.expires_at.slice(0, 10)}.`);
      }
      await refresh();
    } catch (e) {
      toast.error(e.message);
    } finally {
      busy = false;
    }
  }

  // Frees this computer's seat at the licence service, so the key can be
  // turned on on another computer. A confirm first: it needs the key again.
  async function turnOff() {
    if (!confirm("Turn your plan off on this computer? You can turn it on again here or on another computer with your licence key.")) return;
    busy = true;
    try {
      await api.licenseDeactivate();
      toast.success("Your plan is off on this computer. Your licence key can be used on another one.");
      await refresh();
    } catch (e) {
      toast.error(e.message);
    } finally {
      busy = false;
    }
  }

  async function getPlan() {
    try {
      await api.openUrl(PRICING_URL);
    } catch (e) {
      toast.error(e.message);
    }
  }

  const lines = $derived(planLines(license, plan));
</script>

<section class="rounded-2xl border bg-card p-5 shadow-sm" aria-labelledby="billing-title">
  <SectionHead icon={CreditCard} title="Your plan" id="billing-title">
    {#if lines}
      <span class="flex flex-wrap items-center gap-2">
        <Badge variant={lines.paid ? "default" : "muted"}>{lines.title}</Badge>
        {#if lines.detail}<span>{lines.detail}</span>{/if}
      </span>
    {:else if inTauri}
      Loading…
    {:else}
      The plan comes from the app.
    {/if}
  </SectionHead>

  {#if inTauri && license?.active}
    <div class="mt-4 flex flex-wrap items-center justify-between gap-3 rounded-lg bg-background p-3">
      <p class="text-[13px]">Moving to a new computer? Turn the plan off here first.</p>
      <Button size="sm" variant="outline" onclick={turnOff} disabled={busy}>Turn off on this computer</Button>
    </div>
  {/if}

  {#if inTauri && license && !license.active}
    <div class="mt-4 grid gap-3 rounded-lg bg-background p-3">
      <div class="flex flex-wrap items-center justify-between gap-3">
        <p class="text-[13px]">A paid plan adds cloud backup and unlimited clips.</p>
        <Button size="sm" onclick={getPlan}><ExternalLink class="mr-1.5 size-3.5" />See plans</Button>
      </div>
      <form class="flex flex-wrap gap-2" onsubmit={(e) => { e.preventDefault(); if (code.trim()) activate(); }}>
        <label class="sr-only" for="billing-license">License key</label>
        <input id="billing-license" class="cloud-input min-w-0 flex-1 font-mono" bind:value={code} placeholder="OFFL-XXXX-XXXX-XXXX-XXXX" autocomplete="off" spellcheck="false" />
        <Button size="sm" type="submit" disabled={busy || !code.trim()}>Activate</Button>
      </form>
    </div>
  {/if}
</section>

<CameraList />
