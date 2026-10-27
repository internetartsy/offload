<script>
  import { toast } from "svelte-sonner";
  import { api, inTauri } from "$lib/native.js";
  import { Button } from "$lib/components/ui/button/index.js";
  import { Checkbox } from "$lib/components/ui/checkbox/index.js";

  /**
   * Send feedback: one-way to the maintainer, with an optional email for a
   * reply. The technical log goes only when ticked, with private details
   * removed, and "Show what will be sent" displays the exact report first.
   */
  let configured = $state(false);
  let message = $state("");
  let email = $state("");
  let attachLog = $state(false);
  let preview = $state(null);
  let busy = $state(false);

  if (inTauri) api.feedbackState().then((s) => (configured = s.configured)).catch(() => {});

  // Any edit makes an open preview stale, so close it rather than show old text.
  $effect(() => {
    void [message, email, attachLog];
    preview = null;
  });

  async function show() {
    busy = true;
    try {
      preview = await api.feedbackPreview(message, email, attachLog);
    } catch (e) {
      toast.error(e.message);
    } finally {
      busy = false;
    }
  }

  async function send() {
    busy = true;
    try {
      await api.feedbackSend(message, email, attachLog);
      toast.success(email.trim() ? "Sent. Thanks — a reply will come to your email." : "Sent. Thanks for telling us.");
      message = "";
      email = "";
      attachLog = false;
    } catch (e) {
      toast.error(e.message);
    } finally {
      busy = false;
    }
  }
</script>

<section class="rounded-2xl border bg-card/90 p-5 shadow-sm backdrop-blur" aria-labelledby="feedback-title">
  <h2 class="text-[15px] font-semibold tracking-tight" id="feedback-title">Send feedback</h2>
  <p class="mt-1 text-[13px] text-muted-foreground">Something didn't work, or could be better? It goes straight to the person who makes Offload.</p>

  <div class="mt-4 grid gap-3">
    <label class="grid gap-1 text-[12.5px]">
      What happened
      <textarea class="fb-input min-h-24 py-2" bind:value={message} maxlength="4000" placeholder="Pairing worked, then it stopped at Join camera Wi-Fi…"></textarea>
    </label>
    <label class="grid gap-1 text-[12.5px]">
      <span>Your email <span class="text-muted-foreground">(optional, only if you'd like a reply)</span></span>
      <input class="fb-input h-[34px]" type="email" bind:value={email} autocomplete="email" placeholder="you@example.com" />
    </label>
    <label class="flex cursor-pointer items-start gap-2.5 text-[13px]">
      <Checkbox class="mt-0.5" checked={attachLog} onCheckedChange={(v) => (attachLog = v === true)} />
      <span>
        Attach the technical log from the last connection
        <span class="block text-[12px] text-muted-foreground">Wi-Fi passwords, licence keys, your name in folder paths and your network addresses are removed first.</span>
      </span>
    </label>
  </div>

  <div class="mt-4 flex flex-wrap items-center gap-2">
    <Button variant="outline" size="sm" disabled={busy || !message.trim()} onclick={show}>Show what will be sent</Button>
    <Button size="sm" disabled={busy || !message.trim() || !configured} onclick={send}>Send</Button>
    {#if inTauri && !configured}
      <span class="text-[12px] text-muted-foreground">Sending isn't switched on in this version yet. You can still see what would be sent.</span>
    {/if}
  </div>

  {#if preview}
    <div class="mt-4 grid gap-2 rounded-xl bg-black/[0.04] p-3 text-[12.5px] dark:bg-white/[0.05]" aria-live="polite">
      <div class="text-[11.5px] font-medium uppercase tracking-wide text-muted-foreground">Exactly this is sent</div>
      <div><span class="text-muted-foreground">Message:</span> <span class="whitespace-pre-wrap">{preview.message}</span></div>
      <div><span class="text-muted-foreground">Reply to:</span> {preview.email ?? "no email (no reply possible)"}</div>
      <div><span class="text-muted-foreground">App:</span> Offload {preview.app_version} on {preview.os} · install {preview.install.slice(0, 8)}…</div>
      {#if preview.log != null}
        <div class="text-muted-foreground">Log:</div>
        <pre class="max-h-60 overflow-auto whitespace-pre-wrap break-all rounded-lg bg-background p-2 font-mono text-[11px]">{preview.log}</pre>
      {:else}
        <div><span class="text-muted-foreground">Log:</span> not attached</div>
      {/if}
    </div>
  {/if}
</section>

<style>
  .fb-input {
    border-radius: 8px;
    border: 1px solid var(--border);
    background: var(--background);
    padding-left: 10px;
    padding-right: 10px;
    font-size: 13px;
    color: var(--foreground);
  }
  .fb-input:focus-visible {
    outline: 2px solid var(--ring);
    outline-offset: 1px;
  }
</style>
