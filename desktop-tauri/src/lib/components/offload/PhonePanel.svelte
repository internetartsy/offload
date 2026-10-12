<script>
  import Smartphone from "@lucide/svelte/icons/smartphone";
  import QRCode from "qrcode";
  import { Badge } from "$lib/components/ui/badge/index.js";
  import { api } from "$lib/native.js";
  import { bytes } from "$lib/format.js";
  import CopyField from "./CopyField.svelte";

  /** Beta, shown while phone receiving is on: QR to scan, the link, and what arrived. */
  let phone = $state(null);
  let qr = $state("");

  $effect(() => {
    let timer;
    let alive = true;
    async function tick() {
      try {
        phone = await api.phone();
      } catch {
        /* keep the last state */
      }
      if (alive) timer = setTimeout(tick, 2000);
    }
    tick();
    return () => {
      alive = false;
      clearTimeout(timer);
    };
  });

  // Drawn here from the link, so no image has to come from a server.
  $effect(() => {
    if (phone?.url) QRCode.toDataURL(phone.url, { margin: 1, width: 320 }).then((d) => (qr = d));
  });
</script>

{#if phone?.running}
  <div class="rounded-xl bg-card p-5">
    <div class="flex items-center gap-2">
      <span class="flex size-9 items-center justify-center rounded-xl bg-background"><Smartphone class="size-[18px]" /></span>
      <h2 class="text-[16px] font-semibold">Receive from phone</h2>
      <Badge variant="warning">Beta</Badge>
    </div>
    <div class="mt-4 grid gap-5 sm:grid-cols-[160px_minmax(0,1fr)]">
      {#if qr}
        <img src={qr} alt="QR code that opens the phone upload page" class="size-40 rounded-2xl bg-white p-2" />
      {:else}
        <div class="size-40 rounded-2xl bg-background"></div>
      {/if}
      <div class="min-w-0 space-y-3">
        <p class="text-[13.5px] leading-relaxed text-muted-foreground">
          Scan with the Offload phone app, or open the link in the phone's browser. Phone and computer need the same
          Wi-Fi. Clips land in your save folder.
        </p>
        <CopyField label="Phone link" value={phone.url} secret />
        <p class="text-[12px] text-muted-foreground">Pairing code {phone.code}</p>
      </div>
    </div>
    {#if phone.files?.length}
      <ul class="mt-4 divide-y rounded-2xl bg-background">
        {#each phone.files.slice(0, 8) as f (f.id)}
          <li class="flex items-center gap-3 px-4 py-2.5 text-[13px]">
            <span class="min-w-0 flex-1 truncate font-mono">{f.name}</span>
            <span class="tabular-nums text-muted-foreground">{bytes(f.bytes)}</span>
            <Badge variant="success">Received</Badge>
          </li>
        {/each}
      </ul>
    {/if}
  </div>
{/if}
