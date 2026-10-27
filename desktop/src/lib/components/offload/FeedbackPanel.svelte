<script>
  import FeedbackForm from "./FeedbackForm.svelte";

  /** Settings: the Send feedback section. The toolbar opens the same form in a dialog. */
</script>

<section class="rounded-2xl border bg-card/90 p-5 shadow-sm backdrop-blur" aria-labelledby="feedback-title">
  <h2 class="text-[15px] font-semibold tracking-tight" id="feedback-title">Send feedback</h2>
  <p class="mt-1 text-[13px] text-muted-foreground">Something didn't work, or could be better? It goes straight to the person who makes Offload.</p>
  <div class="mt-4"><FeedbackForm /></div>
</section>
