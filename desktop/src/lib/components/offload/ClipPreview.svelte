<script>
  import * as Dialog from "$lib/components/ui/dialog/index.js";
  import { previewUrl } from "$lib/native.js";

  /** Plays one saved clip (media-chrome controls over the webview's own video player). */
  let { path, name = "", onClose } = $props();

  let open = $state(true);
  let src = $state(null);
  let error = $state(null);

  $effect(() => {
    let live = true;
    Promise.all([previewUrl(path), import("media-chrome")])
      .then(([url]) => live && (src = url))
      .catch((e) => live && (error = e?.message ?? String(e)));
    return () => (live = false);
  });
</script>

<Dialog.Root bind:open onOpenChange={(o) => !o && onClose()}>
  <Dialog.Content class="gap-3 p-4 sm:max-w-[760px]">
    <Dialog.Header>
      <Dialog.Title class="truncate font-mono text-[14px]">{name}</Dialog.Title>
      <Dialog.Description class="text-[12px] text-muted-foreground">
        Played from your save folder. Some 360° and H.265 clips won't play here; open them in your editor instead.
      </Dialog.Description>
    </Dialog.Header>
    {#if error}
      <p class="py-8 text-center text-[13px] text-rec" role="alert">{error}</p>
    {:else if !src}
      <p class="py-8 text-center text-[13px] text-muted-foreground" role="status">Opening…</p>
    {:else}
      <media-controller class="aspect-video w-full overflow-hidden rounded-lg bg-black">
        <!-- svelte-ignore a11y_media_has_caption -->
        <video slot="media" {src} preload="metadata" playsinline onerror={() => (error = "This clip can't be played here.")}></video>
        <media-control-bar>
          <media-play-button></media-play-button>
          <media-seek-backward-button seekoffset="5"></media-seek-backward-button>
          <media-seek-forward-button seekoffset="5"></media-seek-forward-button>
          <media-time-range></media-time-range>
          <media-time-display showduration></media-time-display>
          <media-mute-button></media-mute-button>
          <media-playback-rate-button rates="0.25 0.5 1 2"></media-playback-rate-button>
          <media-fullscreen-button></media-fullscreen-button>
        </media-control-bar>
      </media-controller>
    {/if}
  </Dialog.Content>
</Dialog.Root>
