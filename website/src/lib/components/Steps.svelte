<script>
  import SectionHead from "./SectionHead.svelte";
  import { steps } from "../content.js";
</script>

<section class="section" id="how">
  <div class="wrap">
    <SectionHead
      eyebrow="When you click Connect"
      title="Four steps, about half a minute"
      lead="The first time, the camera asks you to approve the computer. After that it connects without asking."
    />
    <ol class="steps">
      {#each steps as step, i}
        <li>
          <span class="n">{i + 1}</span>
          <h3>{step.title}</h3>
          <p>{step.text}</p>
          <code>{step.tech}</code>
        </li>
      {/each}
    </ol>
  </div>
</section>

<style>
  .steps { list-style: none; margin: 0; padding: 0; display: grid; grid-template-columns: repeat(4, 1fr); gap: 16px; counter-reset: step; }
  li { background: var(--card); border-radius: var(--radius); padding: 24px; display: grid; gap: 10px; align-content: start; min-width: 0; }
  .n { width: 30px; height: 30px; border-radius: 50%; background: var(--ink); color: var(--bg); display: grid; place-items: center; font: 600 14px var(--font); }
  h3 { font-size: 20px; font-weight: 600; margin-top: 6px; }
  p { color: var(--muted); font-size: 14.5px; }
  code { color: var(--faint); font-size: 12px; }
  @media (max-width: 900px) { .steps { grid-template-columns: 1fr 1fr; } }
  @media (max-width: 520px) { .steps { grid-template-columns: 1fr; } }
</style>
