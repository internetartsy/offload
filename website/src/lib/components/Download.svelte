<script>
  import { onMount } from "svelte";
  import SectionHead from "./SectionHead.svelte";
  import { downloads } from "../content.js";
  import { CheckCircle2, Mail } from "@lucide/svelte";

  // Lead with the visitor's own system (Mac unless the browser says otherwise).
  let system = $state("mac");
  let model = $state("");
  let email = $state("");
  let status = $state("idle"); // idle | sending | sent | error
  let message = $state("");
  // Cloudflare Turnstile: the mail service refuses requests without a token.
  const enabled = Boolean(downloads.mailEndpoint && downloads.turnstileSiteKey);
  let token = $state("");
  let widget = $state(null); // the container element
  let widgetId = null;

  function loadTurnstile() {
    if (window.turnstile) return Promise.resolve(window.turnstile);
    return new Promise((resolve, reject) => {
      const s = document.createElement("script");
      s.src = "https://challenges.cloudflare.com/turnstile/v0/api.js?render=explicit";
      s.async = true;
      s.onload = () => resolve(window.turnstile);
      s.onerror = () => reject(new Error("The anti-spam check didn't load. Reload the page and try again."));
      document.head.appendChild(s);
    });
  }

  function resetCheck() {
    token = "";
    if (window.turnstile && widgetId !== null) window.turnstile.reset(widgetId);
  }

  onMount(() => {
    const ua = navigator.userAgent;
    system = /Windows/i.test(ua) ? "windows" : /Linux/i.test(ua) && !/Android/i.test(ua) ? "ubuntu" : "mac";
  });

  $effect(() => {
    if (!enabled || !widget || widgetId !== null) return;
    loadTurnstile()
      .then((t) => {
        widgetId = t.render(widget, {
          sitekey: downloads.turnstileSiteKey,
          theme: "auto",
          callback: (value) => (token = value),
          "expired-callback": () => (token = ""),
          "error-callback": () => (token = ""),
        });
      })
      .catch((err) => {
        status = "error";
        message = err.message;
      });
  });

  const chosen = $derived(downloads.systems.find((s) => s.id === system));
  const valid = $derived(/^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(email.trim()));

  async function send(e) {
    e.preventDefault();
    if (!valid || !enabled || !token) return;
    status = "sending";
    message = "";
    try {
      const res = await fetch(downloads.mailEndpoint, {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ email: email.trim(), system, model: model.trim(), turnstile: token }),
      });
      const body = await res.json().catch(() => ({}));
      if (!res.ok) throw new Error(body.error || "That didn't send. Try again in a minute.");
      status = "sent";
    } catch (err) {
      status = "error";
      // A network failure surfaces as a TypeError ("Failed to fetch").
      message = err instanceof TypeError ? "Couldn't reach the mail service. Check your connection and try again." : err.message;
    } finally {
      resetCheck(); // tokens are single use
    }
  }
</script>

<section class="section" id="download">
  <div class="wrap">
    <SectionHead
      eyebrow="Download"
      title="Get the download link in your inbox"
      lead="Enter your email and we'll send the installer straight away. Offload is a small native app: about 4 MB on a Mac. Windows and Ubuntu are coming soon."
    />
    <div class="card">
      {#if status === "sent"}
        <div class="sent" role="status">
          <div class="sent-header">
            <CheckCircle2 size={24} class="sent-icon" />
            <h3>Check your inbox</h3>
          </div>
          <p>We sent the {chosen.name} download link{#if model}&nbsp;for your <strong>{model}</strong>{/if} to <strong>{email.trim()}</strong>. It can take a minute; look in spam if it doesn't show up.</p>
          <button class="link" onclick={() => (status = "idle")}>Send to another address</button>
        </div>
      {:else}
        <form onsubmit={send}>
          <div class="systems" role="radiogroup" aria-label="Your computer">
            {#each downloads.systems as s}
              <button type="button" role="radio" aria-checked={system === s.id} class:on={system === s.id} onclick={() => (system = s.id)}>
                {s.name}{#if s.soon}<small>&nbsp;· soon</small>{/if}
              </button>
            {/each}
          </div>
          <p class="req">{chosen.req} · {chosen.files.map((f) => f.file).join(" or ")}</p>
          {#if chosen.soon}
            <p class="soon">Offload for {chosen.name} is coming soon: the same app as on the Mac, released once it has been tested with real cameras. The Mac app is ready today.</p>
          {:else}
          <div class="row">
            {#if downloads.cameraModels}
              <label class="sr" for="dl-model">Camera</label>
              <select id="dl-model" class="model-select" bind:value={model}>
                <option value="">Any camera</option>
                {#each downloads.cameraModels as g}
                  <optgroup label={g.label}>
                    {#each g.models as m}
                      <option value={m}>{m}</option>
                    {/each}
                  </optgroup>
                {/each}
              </select>
            {/if}
            <label class="sr" for="dl-email">Email</label>
            <input id="dl-email" type="email" placeholder="you@example.com" autocomplete="email" bind:value={email} required />
            <button type="submit" class="go" disabled={!valid || !token || status === "sending" || !enabled}>
              <Mail size={16} aria-hidden="true" />
              {status === "sending" ? "Sending…" : `Email me the ${chosen.name} link`}
            </button>
          </div>
          {#if enabled}<div class="check" bind:this={widget}></div>{/if}
          {#if status === "error"}<p class="err" role="alert">{message}</p>{/if}
          {#if !enabled}
            <p class="soon">Email delivery isn't switched on yet. It opens with the first public release.</p>
          {/if}
          <p class="how">{chosen.how}</p>
          <p class="fine">We only use your email to send this link.</p>
          {/if}
        </form>
      {/if}
    </div>
  </div>
</section>

<style>
  .card { background: var(--card); box-shadow: var(--card-shadow); border-radius: var(--radius); padding: 28px; max-width: 720px; }
  form { display: grid; gap: 14px; }
  .systems { display: inline-flex; flex-wrap: wrap; gap: 4px; padding: 5px; background: var(--chip); border-radius: 999px; justify-self: start; }
  .systems button { border: 0; background: transparent; color: var(--muted); font: 600 14px var(--font); padding: 8px 18px; border-radius: 999px; cursor: pointer; }
  .systems button.on { background: var(--ink); color: var(--bg); }
  .req { color: var(--muted); font-size: 13.5px; }
  .row { display: flex; flex-wrap: wrap; gap: 10px; }
  .model-select { flex: 0 1 200px; min-width: 160px; font: 500 15px var(--font); padding: 13px 18px; border-radius: 999px; border: 1px solid var(--line); background: var(--chip); color: var(--text); cursor: pointer; }
  .model-select:focus { outline: 2px solid var(--ink); outline-offset: 1px; }
  input { flex: 1 1 240px; min-width: 0; font: 500 16px var(--font); padding: 13px 18px; border-radius: 999px; border: 1px solid var(--line); background: var(--chip); color: var(--text); }
  input:focus { outline: 2px solid var(--ink); outline-offset: 1px; }
  .go { display: inline-flex; align-items: center; justify-content: center; gap: 8px; flex: 0 0 auto; border: 0; cursor: pointer; font: 600 15px var(--font); padding: 13px 22px; border-radius: 999px; background: var(--ink); color: var(--bg); box-shadow: 0 10px 28px -10px var(--glow); }
  .go:disabled { opacity: 0.45; cursor: not-allowed; }
  .check { min-height: 65px; }
  .err { color: var(--rec); font-size: 14px; }
  .soon { color: var(--muted); font-size: 14px; }
  .how, .fine { color: var(--muted); font-size: 13.5px; }
  .sent-header { display: flex; align-items: center; gap: 10px; }
  :global(.sent-icon) { color: var(--ok); flex: none; }
  .sent h3 { font-size: 22px; font-weight: 600; margin: 0; }
  .sent p { color: var(--muted); margin-top: 8px; }
  .link { margin-top: 14px; border: 0; background: none; padding: 0; color: var(--text); font: 600 14px var(--font); cursor: pointer; text-decoration: underline; }
  .sr { position: absolute; width: 1px; height: 1px; overflow: hidden; clip: rect(0 0 0 0); }
  @media (max-width: 560px) { .go { flex: 1 1 100%; } }
</style>
