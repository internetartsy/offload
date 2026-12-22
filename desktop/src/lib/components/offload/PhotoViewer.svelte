<script>
  import { onMount } from "svelte";
  import { toast } from "svelte-sonner";
  import { photoUrls } from "$lib/native.js";
  import "photoswipe/style.css";

  /**
   * Full-screen viewer for photos copied from the camera (PhotoSwipe): swipe
   * or use the arrow keys between them, pinch or scroll to zoom. Only JPEG
   * and PNG in a save folder are shown; DNG and HEIC open in a photo app.
   * Each photo's size is read when it loads, so opening is quick.
   * @type {{ paths: string[], start?: number, onClose: () => void }}
   */
  let { paths, start = 0, onClose } = $props();

  /** @param {string} path */
  const nameOf = (path) => path.split(/[\\/]/).pop() ?? "";

  onMount(() => {
    let live = true;
    /** @type {any} */
    let viewer = null;
    Promise.all([photoUrls(paths), import("photoswipe")])
      .then(([shown, { default: PhotoSwipe }]) => {
        if (!live) return;
        if (!shown.length) throw new Error("These photos can't be shown here. Open them in your photo app instead.");
        const items = shown.map(({ src, path }) => ({ src, width: 1600, height: 900, alt: nameOf(path) }));
        const first = Math.max(0, shown.findIndex((p) => nameOf(p.path) === nameOf(paths[start] ?? "")));
        viewer = new PhotoSwipe({ dataSource: items, index: first, bgOpacity: 0.92, showHideAnimationType: "fade" });
        viewer.on("destroy", () => {
          viewer = null;
          onClose();
        });
        viewer.init();
        // Real sizes, read one at a time in the background.
        (async () => {
          for (const [i, item] of items.entries()) {
            const img = new Image();
            img.src = item.src;
            await img.decode().catch(() => {});
            if (!live || !img.naturalWidth) continue;
            item.width = img.naturalWidth;
            item.height = img.naturalHeight;
            viewer?.refreshSlideContent(i);
          }
        })();
      })
      .catch((e) => {
        if (!live) return;
        toast.error(e?.message ?? String(e));
        onClose();
      });
    return () => {
      live = false;
      viewer?.destroy();
    };
  });
</script>
