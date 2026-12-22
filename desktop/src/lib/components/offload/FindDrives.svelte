<script>
  import Search from "@lucide/svelte/icons/search";
  import HardDrive from "@lucide/svelte/icons/hard-drive";
  import Server from "@lucide/svelte/icons/server";
  import { Button } from "$lib/components/ui/button/index.js";
  import { api } from "$lib/native.js";
  import { bytes } from "$lib/format.js";

  /**
   * One button that looks for where footage could go: drives plugged into
   * this computer, and WebDAV or SMB servers that answer on the local
   * network. Only looks; it connects to nothing. Picking one hands it to the
   * caller: `onDrive` for a drive, `onServer` for a server. A list shows only
   * when its handler is given.
   */
  let { onDrive = undefined, onServer = undefined, disabled = false } = $props();

  let looking = $state(false);
  let looked = $state(false);
  let drives = $state([]);
  let servers = $state([]);
  let problem = $state("");

  const KIND = { webdav: "WebDAV", webdavs: "WebDAV (secure)", smb: "File sharing (SMB)" };

  async function look() {
    looking = true;
    problem = "";
    const [d, s] = await Promise.allSettled([
      onDrive ? api.listDrives() : Promise.resolve({ drives: [] }),
      onServer ? api.findNetworkDrives(3) : Promise.resolve({ found: [] }),
    ]);
    drives = d.status === "fulfilled" ? (d.value.drives ?? []) : [];
    servers = s.status === "fulfilled" ? (s.value.found ?? []) : [];
    const failed = [d, s].find((r) => r.status === "rejected");
    problem = failed ? failed.reason?.message || String(failed.reason) : "";
    looked = true;
    looking = false;
  }

  const nothing = $derived(looked && !problem && drives.length === 0 && servers.length === 0);
</script>

<div class="grid gap-2">
  <div>
    <Button size="sm" variant="outline" onclick={look} disabled={disabled || looking}>
      <Search />{looking ? "Looking…" : looked ? "Look again" : onServer && !onDrive ? "Find on my network" : "Find my drives"}
    </Button>
  </div>

  {#if problem}
    <p class="text-[12.5px] text-destructive" role="alert">{problem}</p>
  {/if}
  {#if nothing}
    <p class="text-[12.5px] text-muted-foreground">
      {onServer && !onDrive ? "No server answered on this network." : "No drive found. Plug one in and look again."}
    </p>
  {/if}

  {#if drives.length}
    <ul class="grid gap-1" aria-label="Drives found">
      {#each drives as d (d.mount_point)}
        <li class="flex items-center gap-3 rounded-lg bg-card px-3 py-2">
          <HardDrive class="size-4 shrink-0 text-muted-foreground" aria-hidden="true" />
          <div class="min-w-0 flex-1">
            <div class="truncate text-[13px] font-medium">{d.name || d.mount_point}</div>
            <div class="truncate text-[12px] text-muted-foreground tabular-nums">{bytes(d.free_bytes)} free of {bytes(d.total_bytes)}{d.removable ? " · removable" : ""}</div>
          </div>
          <Button size="sm" variant="ghost" {disabled} onclick={() => onDrive(d)} aria-label={`Use ${d.name || d.mount_point}`}>Use</Button>
        </li>
      {/each}
    </ul>
  {/if}

  {#if servers.length}
    <ul class="grid gap-1" aria-label="Servers found">
      {#each servers as s (s.url)}
        <li class="flex items-center gap-3 rounded-lg bg-card px-3 py-2">
          <Server class="size-4 shrink-0 text-muted-foreground" aria-hidden="true" />
          <div class="min-w-0 flex-1">
            <div class="truncate text-[13px] font-medium">{s.name}</div>
            <div class="truncate text-[12px] text-muted-foreground">{KIND[s.kind] ?? s.kind} · {s.host}</div>
          </div>
          <Button size="sm" variant="ghost" {disabled} onclick={() => onServer(s)} aria-label={`Set up ${s.name}`}>Set up</Button>
        </li>
      {/each}
    </ul>
  {/if}
</div>
