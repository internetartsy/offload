<script>
  import * as Dialog from "$lib/components/ui/dialog/index.js";
  import FeedbackForm from "./FeedbackForm.svelte";

  /** The toolbar's feedback button opens this: the same form as in Settings. */
  let { open = $bindable(false) } = $props();
</script>

<Dialog.Root bind:open>
  <Dialog.Content class="gap-0 overflow-hidden rounded-2xl p-0 sm:max-w-lg">
    <Dialog.Header class="px-5 pb-3 pt-5 text-left">
      <Dialog.Title class="text-[17px] font-semibold tracking-tight">Send feedback</Dialog.Title>
      <Dialog.Description class="text-[13px]">
        Something didn't work, or could be better? It goes straight to the person who makes Offload.
      </Dialog.Description>
    </Dialog.Header>
    <!-- The preview can carry a long log, so the body scrolls rather than outgrowing the window. -->
    <div class="max-h-[min(70vh,560px)] overflow-y-auto px-5 pb-5">
      <FeedbackForm onSent={() => (open = false)} />
    </div>
  </Dialog.Content>
</Dialog.Root>
