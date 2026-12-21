<script>
  import { Button } from "$lib/components/ui/button/index.js";
  import { copyText } from "$lib/native.js";

  /** A value to copy (Wi-Fi password, phone link). Secrets stay dotted until shown. */
  let { label, value = "", secret = false } = $props();
  let copied = $state(false);
  let revealed = $state(false);
  const shown = $derived(!secret || revealed);

  async function copy() {
    try {
      await copyText(value);
      copied = true;
      setTimeout(() => (copied = false), 1500);
    } catch {
      revealed = true; // clipboard blocked: show it so it can be typed
    }
  }
</script>

<div>
  <div class="mb-1 text-[12px] font-medium text-muted-foreground">{label}</div>
  <div class="flex items-center gap-1.5 rounded-lg border bg-background py-1 pl-3 pr-1">
    <code class="min-w-0 flex-1 truncate font-mono text-[13px]">
      {shown ? value : "•".repeat(Math.min(12, value.length))}
    </code>
    {#if secret}
      <Button variant="ghost" size="sm" onclick={() => (revealed = !revealed)}>{revealed ? "Hide" : "Show"}</Button>
    {/if}
    <Button variant="outline" size="sm" onclick={copy}>{copied ? "Copied" : "Copy"}</Button>
  </div>
</div>
