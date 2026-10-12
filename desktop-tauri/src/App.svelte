<script>
  // Step 1 shell: the Offload look on Tauri + Svelte + shadcn-svelte.
  // Screens (camera list, save dialog, file chooser, transfer) come in step 2.
  import { ModeWatcher, toggleMode, mode } from "mode-watcher";
  import { toast } from "svelte-sonner";
  import Bluetooth from "@lucide/svelte/icons/bluetooth";
  import Moon from "@lucide/svelte/icons/moon";
  import Sun from "@lucide/svelte/icons/sun";
  import Settings from "@lucide/svelte/icons/settings";
  import { Button } from "$lib/components/ui/button/index.js";
  import { Badge } from "$lib/components/ui/badge/index.js";
  import { Toaster } from "$lib/components/ui/sonner/index.js";
  import * as Tabs from "$lib/components/ui/tabs/index.js";
  import { appVersion } from "$lib/native.js";

  let version = $state("");
  appVersion().then((v) => (version = v));
</script>

<ModeWatcher />
<Toaster position="bottom-center" />

<div class="relative flex min-h-full flex-col">
  <div class="hero-sky pointer-events-none absolute inset-x-0 top-0 h-[560px]" aria-hidden="true"></div>

  <!-- The window's own title bar is hidden; this pill is the drag area. -->
  <header class="sticky top-3 z-20 px-4" data-tauri-drag-region>
    <div
      class="mx-auto flex h-14 max-w-3xl items-center gap-2 rounded-[18px] bg-white/90 px-3 shadow-[0_1px_0_rgb(0_0_0/0.06),0_12px_32px_-14px_rgb(0_0_0/0.3)] backdrop-blur dark:bg-neutral-900/90"
      data-tauri-drag-region
    >
      <div class="flex items-center gap-2.5 pl-1" data-tauri-drag-region>
        <span class="relative size-7 rounded-lg bg-primary" aria-hidden="true">
          <span class="absolute right-1.5 top-1.5 size-2 rounded-full bg-rec"></span>
        </span>
        <span class="text-[16px] font-semibold tracking-tight">Offload</span>
        <Badge variant="secondary" class="border-border">Tauri preview</Badge>
      </div>
      <div class="flex-1" data-tauri-drag-region></div>
      <Button variant="ghost" size="icon" aria-label="Settings"><Settings /></Button>
      <Button variant="ghost" size="icon" aria-label="Toggle dark mode" onclick={toggleMode}>
        {#if mode.current === "dark"}<Sun />{:else}<Moon />{/if}
      </Button>
    </div>
  </header>

  <main class="relative mx-auto w-full max-w-3xl flex-1 px-4 py-12 text-center">
    <h1 class="text-[44px] font-semibold leading-[1.05] tracking-[-0.03em] text-white">Bring your footage home</h1>
    <p class="mx-auto mt-4 max-w-md text-[16px] text-white/85">
      Switch on your camera and keep it close. Clips copy straight to this computer over the camera's own Wi-Fi.
    </p>
    <div class="mt-8 flex justify-center">
      <Button size="lg" variant="secondary" onclick={() => toast("The camera search arrives in step 4.")}>
        <Bluetooth /> Find my camera
      </Button>
    </div>

    <div class="mx-auto mt-14 max-w-md rounded-xl bg-card p-5 text-left">
      <Tabs.Root value="camera">
        <Tabs.List class="w-full">
          <Tabs.Trigger value="camera">From the camera</Tabs.Trigger>
          <Tabs.Trigger value="phone">From your phone</Tabs.Trigger>
        </Tabs.List>
        <Tabs.Content value="camera" class="pt-3 text-[13.5px] text-muted-foreground">
          Bluetooth pairs, the computer joins the camera's Wi-Fi, and new clips copy at full quality.
        </Tabs.Content>
        <Tabs.Content value="phone" class="pt-3 text-[13.5px] text-muted-foreground">
          Beta: scan a QR code with your phone and send clips over the same Wi-Fi.
        </Tabs.Content>
      </Tabs.Root>
    </div>
  </main>

  <footer class="relative mx-auto w-full max-w-3xl px-4 pb-6 text-[12px] text-muted-foreground">
    Offload {version || "…"} · Tauri + Svelte preview. Files are only read from the camera, never changed or deleted.
  </footer>
</div>
