<script>
  import { animateList } from "$lib/animate.js";
  import Plus from "@lucide/svelte/icons/plus";
  import Folder from "@lucide/svelte/icons/folder";
  import Trash2 from "@lucide/svelte/icons/trash-2";
  import Plug from "@lucide/svelte/icons/plug";
  import { toast } from "svelte-sonner";
  import { Button } from "$lib/components/ui/button/index.js";
  import { Badge } from "$lib/components/ui/badge/index.js";
  import * as RadioGroup from "$lib/components/ui/radio-group/index.js";
  import { api } from "$lib/native.js";
  import { os } from "$lib/platform.js";
  import FindDrives from "./FindDrives.svelte";

  /**
   * The saved cloud destinations and the form that adds one. Shared by the
   * Settings tab and the panel under a finished copy, so the two can't drift.
   *
   * mode "pick"   — choose one to send to (radio), plus Add.
   * mode "manage" — look after them: test the connection, remove, plus Add.
   *
   * Secrets go straight to the engine, which puts them in the OS keychain;
   * nothing here keeps one past the save.
   */
  let { destinations = [], mode = "pick", selected = $bindable(""), disabled = false, googleDrive = false, onchange = () => {} } = $props();

  let busy = $state(false);
  let adding = $state(false);
  let kind = $state("webdav");
  let form = $state({ name: "", endpoint: "", username: "", root: "Offload", region: "auto", bucket: "", access_key_id: "", path: "", key: "" });
  let secret = $state("");

  const KINDS = [
    ["webdav", "WebDAV / Nextcloud"],
    ["s3", "S3 / R2 / MinIO"],
    ["folder", "Folder / NAS"],
    // SFTP drives the system ssh, which the engine only has on macOS and Linux.
    ...(os === "macos" || os === "linux" ? [["sftp", "SFTP (SSH)"]] : []),
    ["google_drive", "Google Drive"],
  ];
  // Kinds that sign in without a password Offload keeps.
  const NO_SECRET = new Set(["folder", "sftp"]);

  // Google Drive: the sign-in happens in the browser; this waits for it.
  let signingIn = $state(false);
  async function signInToGoogle() {
    signingIn = true;
    try {
      const r = await api.cloudGoogleSignIn(form.name, form.root);
      toast.success(`Signed in as ${r.account}`);
      reset();
      selected = r.id;
      await onchange();
    } catch (e) {
      toast.error(e.message);
    } finally {
      signingIn = false;
    }
  }

  async function act(fn, done) {
    busy = true;
    try {
      const r = await fn();
      if (done) toast.success(done(r));
      await onchange();
      return r;
    } catch (e) {
      toast.error(e.message);
    } finally {
      busy = false;
    }
  }

  function reset() {
    form = { name: "", endpoint: "", username: "", root: "Offload", region: "auto", bucket: "", access_key_id: "", path: "", key: "" };
    secret = "";
    adding = false;
  }

  // Filling in a known S3-compatible service; the person still adds bucket and keys.
  const S3_PRESETS = [
    { label: "AWS S3", endpoint: "", region: "us-east-1" },
    { label: "Cloudflare R2", endpoint: "https://<account-id>.r2.cloudflarestorage.com", region: "auto", tip: "Replace <account-id> with your Cloudflare account ID." },
    { label: "Backblaze B2", endpoint: "https://s3.us-west-004.backblazeb2.com", region: "us-west-004" },
    { label: "Wasabi", endpoint: "https://s3.wasabisys.com", region: "us-east-1" },
    { label: "MinIO", endpoint: "http://127.0.0.1:9000", region: "us-east-1" },
  ];

  function applyPreset(p) {
    form.endpoint = p.endpoint;
    form.region = p.region;
    if (!form.name) form.name = p.label;
    if (p.tip) toast.info(p.tip);
  }

  // A server found on the network: open the form filled in, so the person
  // only signs in. The password goes to the keychain on save, as for any
  // destination. An SMB share is mounted by the computer, then picked as a folder.
  function setUp(found) {
    form.name = found.name;
    if (found.kind === "smb") {
      kind = "folder";
      toast.info(`Connect to ${found.url} in your computer's file manager, then pick it here.`);
    } else {
      kind = "webdav";
      form.endpoint = found.url;
    }
    adding = true;
  }

  async function chooseFolder() {
    const path = await api.chooseCloudFolder().catch((e) => {
      toast.error(e.message);
      return null;
    });
    if (path) {
      form.path = path;
      if (!form.name) form.name = path.split(/[\\/]/).filter(Boolean).pop();
    }
  }

  async function save() {
    const destination =
      kind === "webdav"
        ? { id: "", name: form.name, kind, endpoint: form.endpoint.trim(), username: form.username.trim(), root: form.root }
        : kind === "s3"
          ? { id: "", name: form.name, kind, endpoint: form.endpoint.trim(), region: form.region.trim(), bucket: form.bucket.trim(), access_key_id: form.access_key_id.trim(), root: form.root }
          : kind === "sftp"
            ? { id: "", name: form.name, kind, endpoint: form.endpoint.trim(), user: form.username.trim(), key: form.key.trim(), root: form.root }
            : { id: "", name: form.name, kind, path: form.path };
    const saved = await act(() => api.cloudSaveDestination(destination, NO_SECRET.has(kind) ? null : secret));
    if (!saved) return;
    reset();
    selected = saved.id;
    await act(() => api.cloudTestDestination(saved.id), (r) => `Connected to ${r.destination}`);
  }

  async function remove(d) {
    if (!confirm(`Remove ${d.name}? Offload forgets its password and what it already sent there. Nothing in the cloud is deleted.`)) return;
    await act(() => api.cloudRemoveDestination(d.id));
    if (selected === d.id) selected = "";
  }
</script>

{#if destinations.length}
  {#if mode === "pick"}
    <RadioGroup.Root bind:value={selected} class="gap-1" aria-label="Cloud destination">
      {#each destinations as d (d.id)}
        <label class={["flex cursor-pointer items-center gap-3 rounded-lg px-3 py-2", d.id === selected ? "bg-muted" : "hover:bg-muted/60"]}>
          <span class="min-w-0 flex-1">
            <span class="block truncate text-[14px] font-medium">{d.name}</span>
            <span class="block truncate text-[12px] text-muted-foreground">{d.label}{d.has_secret ? "" : d.kind === "google_drive" ? " · signed out" : " · password missing"}</span>
          </span>
          <RadioGroup.Item value={d.id} />
        </label>
      {/each}
    </RadioGroup.Root>
  {:else}
    <ul class="grid gap-1" use:animateList>
      {#each destinations as d (d.id)}
        <li class="flex items-center gap-2 rounded-lg px-3 py-2 hover:bg-muted/60">
          <span class="min-w-0 flex-1">
            <span class="flex items-center gap-2">
              <span class="truncate text-[14px] font-medium">{d.name}</span>
              {#if !d.has_secret}<Badge variant="destructive">{d.kind === "google_drive" ? "Signed out" : "Password missing"}</Badge>{/if}
            </span>
            <span class="block truncate text-[12px] text-muted-foreground">{d.label}</span>
          </span>
          <Button size="sm" variant="ghost" disabled={busy || disabled} title="Check the connection" onclick={() => act(() => api.cloudTestDestination(d.id), (r) => `Connected to ${r.destination}`)}>
            <Plug class="size-4" /><span class="sr-only">Test {d.name}</span>
          </Button>
          <Button size="sm" variant="ghost" disabled={busy || disabled} title="Remove" onclick={() => remove(d)}>
            <Trash2 class="size-4" /><span class="sr-only">Remove {d.name}</span>
          </Button>
        </li>
      {/each}
    </ul>
  {/if}
{/if}

{#if adding}
  <div class="mt-2 grid gap-3 rounded-lg border p-3">
    <div class="flex flex-wrap gap-1" role="tablist" aria-label="Kind of destination">
      {#each KINDS as [k, label] (k)}
        <button role="tab" aria-selected={kind === k} class={["rounded-full px-3 py-1 text-[12.5px]", kind === k ? "bg-foreground text-background" : "bg-muted hover:bg-muted/70"]} onclick={() => (kind = k)}>{label}</button>
      {/each}
    </div>
    <label class="grid gap-1 text-[12.5px]">Name<input class="cloud-input" bind:value={form.name} placeholder={kind === "google_drive" ? "Google Drive" : "Studio NAS"} /></label>
    {#if kind === "google_drive"}
      <label class="grid gap-1 text-[12.5px]">Folder in My Drive<input class="cloud-input" bind:value={form.root} placeholder="Offload" /></label>
      <p class="text-[12px] text-muted-foreground">
        {#if googleDrive}
          Google opens in your browser. Offload only gets access to the files it puts in your Drive, nothing else there. The sign-in is kept in this computer's keychain.
        {:else}
          Google Drive isn't set up in this build of Offload yet.
        {/if}
      </p>
      <div class="flex gap-2">
        <Button size="sm" disabled={busy || disabled || signingIn || !googleDrive} onclick={signInToGoogle}>{signingIn ? "Finish signing in in your browser…" : "Sign in with Google…"}</Button>
        <Button size="sm" variant="ghost" onclick={reset} disabled={signingIn}>Cancel</Button>
      </div>
    {:else if kind === "webdav"}
      <label class="grid gap-1 text-[12.5px]">Server address<input class="cloud-input" bind:value={form.endpoint} placeholder="https://cloud.example.com/remote.php/dav/files/you" /></label>
      <div class="grid grid-cols-1 gap-3 sm:grid-cols-2">
        <label class="grid gap-1 text-[12.5px]">User name<input class="cloud-input" bind:value={form.username} autocomplete="username" /></label>
        <label class="grid gap-1 text-[12.5px]">Password or app password<input class="cloud-input" type="password" bind:value={secret} autocomplete="current-password" /></label>
      </div>
    {:else if kind === "s3"}
      <div class="flex flex-wrap gap-1" aria-label="Fill in a provider">
        {#each S3_PRESETS as preset (preset.label)}
          <button type="button" class="rounded-md border bg-muted/50 px-2 py-0.5 text-[11.5px] font-medium hover:bg-muted" onclick={() => applyPreset(preset)}>{preset.label}</button>
        {/each}
      </div>
      <label class="grid gap-1 text-[12.5px]">Endpoint (empty for AWS)<input class="cloud-input" bind:value={form.endpoint} placeholder="https://&lt;account&gt;.r2.cloudflarestorage.com" /></label>
      <div class="grid grid-cols-1 gap-3 sm:grid-cols-2">
        <label class="grid gap-1 text-[12.5px]">Bucket<input class="cloud-input" bind:value={form.bucket} /></label>
        <label class="grid gap-1 text-[12.5px]">Region<input class="cloud-input" bind:value={form.region} /></label>
        <label class="grid gap-1 text-[12.5px]">Access key ID<input class="cloud-input" bind:value={form.access_key_id} /></label>
        <label class="grid gap-1 text-[12.5px]">Secret access key<input class="cloud-input" type="password" bind:value={secret} /></label>
      </div>
    {:else if kind === "sftp"}
      <div class="grid grid-cols-1 gap-3 sm:grid-cols-2">
        <label class="grid gap-1 text-[12.5px]">Server<input class="cloud-input" bind:value={form.endpoint} placeholder="nas.local or nas.local:2222" autocomplete="off" spellcheck="false" /></label>
        <label class="grid gap-1 text-[12.5px]">User name<input class="cloud-input" bind:value={form.username} autocomplete="username" /></label>
      </div>
      <label class="grid gap-1 text-[12.5px]">SSH key file (empty for your usual keys)<input class="cloud-input font-mono" bind:value={form.key} placeholder="/Users/you/.ssh/id_ed25519" autocomplete="off" spellcheck="false" /></label>
      <p class="text-[12px] text-muted-foreground">Signs in with your SSH key; no password is kept. Connect to the server once with ssh in Terminal first, so it's a server this computer already trusts.</p>
    {:else}
      <div class="flex items-center gap-2">
        <code class="min-w-0 flex-1 truncate rounded-md border px-2 py-1.5 font-mono text-[12px]">{form.path || "No folder chosen"}</code>
        <Button size="sm" variant="outline" onclick={chooseFolder}><Folder class="mr-1.5 size-4" />Choose…</Button>
      </div>
    {/if}
    {#if kind !== "folder" && kind !== "google_drive"}
      <label class="grid gap-1 text-[12.5px]">Folder on the server<input class="cloud-input" bind:value={form.root} /></label>
      {#if kind !== "sftp"}<p class="text-[12px] text-muted-foreground">The password is kept in this computer's keychain, never in Offload's settings.</p>{/if}
    {/if}
    {#if kind !== "google_drive"}
    <div class="flex gap-2">
      <Button size="sm" disabled={busy || disabled} onclick={save}>Save and test</Button>
      <Button size="sm" variant="ghost" onclick={reset}>Cancel</Button>
    </div>
    {/if}
  </div>
{:else}
  <Button size="sm" variant="outline" class="mt-2" disabled={disabled} onclick={() => (adding = true)}><Plus class="mr-1.5 size-4" />Add destination</Button>
  <div class="mt-2"><FindDrives onServer={setUp} {disabled} /></div>
{/if}

<style>
  :global(.cloud-input) {
    height: 34px;
    border-radius: 8px;
    border: 1px solid var(--border);
    background: var(--background);
    padding: 0 10px;
    font-size: 13px;
    color: var(--foreground);
  }
  :global(.cloud-input:focus-visible) {
    outline: 2px solid var(--ring);
    outline-offset: 1px;
  }
</style>
