<script>
  // The sign-in gate. Shown full-window only when the engine reports the app
  // is gated (`require_login`) and nobody is signed in — see
  // docs/ACCOUNT-LOGIN.md and src-tauri/src/lib.rs (`account_*`).
  import { Button } from "$lib/components/ui/button/index.js";
  import { api } from "$lib/native.js";
  import LogIn from "@lucide/svelte/icons/log-in";

  let { onSignedIn } = $props();

  let busy = $state(false);
  let error = $state("");

  async function google() {
    busy = true;
    error = "";
    try {
      await api.accountSignInGoogle();
      onSignedIn?.();
    } catch (e) {
      error = e.message;
    } finally {
      busy = false;
    }
  }
</script>

<div class="relative grid h-full place-items-center p-6" data-tauri-drag-region>
  <!-- The same brand wash as the Transfer screen. -->
  <div class="hero-sky pointer-events-none absolute inset-0 -z-10" aria-hidden="true"></div>

  <section class="w-full max-w-sm rounded-2xl border bg-card p-6 text-center shadow-[0_18px_40px_-28px_rgb(0_0_0/0.6)]">
    <div class="mx-auto mb-4 grid size-11 place-items-center rounded-xl bg-background text-rec">
      <LogIn class="size-5" />
    </div>
    <h1 class="text-lg font-semibold tracking-tight">Sign in to Offload</h1>
    <p class="mt-1 text-[13px] text-muted-foreground">Offload is locked until you sign in to your account.</p>

    <div class="mt-5 grid gap-2.5">
      <Button class="press w-full" disabled={busy} onclick={google}>
        {busy ? "Signing in…" : "Continue with Google"}
      </Button>
      <Button variant="outline" class="w-full" disabled aria-disabled="true">
        Continue with Apple
        <span class="ml-1.5 rounded bg-muted px-1.5 py-0.5 text-[10.5px] font-medium text-muted-foreground">Coming soon</span>
      </Button>
    </div>

    {#if error}
      <p class="mt-3 text-[12.5px] text-destructive" role="alert">{error}</p>
    {/if}

    <p class="mt-4 text-[11.5px] leading-relaxed text-muted-foreground">
      Offload only uses your name and email to identify your account. Your footage never leaves your computer.
    </p>
  </section>
</div>
