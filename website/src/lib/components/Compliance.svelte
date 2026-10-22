<script>
  import SectionHead from "./SectionHead.svelte";
  import { compliance } from "../content.js";
  import { reveal } from "../motion.js";
  import { ShieldCheck, Lock, EyeOff, FileCheck } from "@lucide/svelte";

  const icons = [ShieldCheck, EyeOff, FileCheck, Lock];
</script>

<section class="section" id="compliance">
  <div class="wrap">
    <SectionHead eyebrow={compliance.eyebrow} title={compliance.title} lead={compliance.lead} />
    <div class="grid" use:reveal={{ stagger: 0.1 }}>
      {#each compliance.pillars as pillar, i}
        {@const Icon = icons[i % icons.length]}
        <article class="card" data-stagger>
          <div class="icon-wrap">
            <Icon size={20} class="icon" />
          </div>
          <h3>{pillar.title}</h3>
          <p>{pillar.text}</p>
        </article>
      {/each}
    </div>
    <p class="trademark">{compliance.trademarks}</p>
  </div>
</section>

<style>
  .grid { display: grid; grid-template-columns: repeat(4, 1fr); gap: 16px; margin-top: 8px; }
  .card {
    background: var(--card); box-shadow: var(--card-shadow); border-radius: var(--radius); padding: 22px; display: grid; gap: 10px; align-content: start; min-width: 0;
    transition: transform 0.4s cubic-bezier(0.2, 0.7, 0.2, 1), box-shadow 0.4s;
  }
  .card:hover { transform: translateY(-3px); box-shadow: 0 20px 44px -20px rgb(0 0 0 / 0.2); }
  .icon-wrap {
    width: 36px; height: 36px; border-radius: 10px; background: var(--chip); display: flex; align-items: center; justify-content: center;
  }
  :global(.icon) { color: var(--ok); }
  h3 { font-size: 17px; font-weight: 600; }
  p { color: var(--muted); font-size: 14px; line-height: 1.5; }
  .trademark { margin-top: 24px; color: var(--faint); font-size: 12.5px; line-height: 1.5; text-align: center; max-width: 80ch; margin-inline: auto; }
  @media (max-width: 900px) { .grid { grid-template-columns: repeat(2, 1fr); } }
  @media (max-width: 560px) { .grid { grid-template-columns: 1fr; } }
</style>
