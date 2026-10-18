<script>
  import { onMount } from "svelte";
  import { pricing } from "../content.js";
  import { gsap, ScrollTrigger, reveal, reduced } from "../motion.js";

  const targets = [
    { name: "NAS or any folder", sub: "SMB, external drive" },
    { name: "Nextcloud · WebDAV", sub: "your own server" },
    { name: "S3 · R2 · MinIO", sub: "any S3-compatible bucket" },
  ];

  let section;

  onMount(() => {
    if (reduced()) return;
    const ctx = gsap.context(() => {
      // Mac card slides in from left
      gsap.from(".mac", {
        x: -60, autoAlpha: 0, duration: 1, ease: "power3.out",
        scrollTrigger: { trigger: ".flow", start: "top 80%", once: true },
      });

      // Wires draw in sequentially
      gsap.utils.toArray(".wire").forEach((wire, i) => {
        gsap.from(wire, {
          scaleX: 0, transformOrigin: "left center", duration: 0.8,
          delay: 0.3 + i * 0.15, ease: "power2.inOut",
          scrollTrigger: { trigger: ".flow", start: "top 75%", once: true },
        });
      });

      // Destination cards slide in from right, staggered
      gsap.utils.toArray(".dest li").forEach((card, i) => {
        gsap.from(card, {
          x: 50, autoAlpha: 0, duration: 0.7,
          delay: 0.6 + i * 0.12, ease: "power3.out",
          scrollTrigger: { trigger: ".flow", start: "top 75%", once: true },
        });
      });

      // "Saved once" badges pop in after cards
      gsap.utils.toArray(".saved").forEach((badge, i) => {
        gsap.from(badge, {
          scale: 0, autoAlpha: 0, duration: 0.4,
          delay: 1.0 + i * 0.1, ease: "back.out(2)",
          scrollTrigger: { trigger: ".flow", start: "top 75%", once: true },
        });
      });

      // Subtle float on destination cards
      gsap.utils.toArray(".dest li").forEach((card, i) => {
        gsap.to(card, {
          y: -4 - i * 2, duration: 2.4 + i * 0.3, ease: "sine.inOut",
          repeat: -1, yoyo: true, delay: i * 0.4,
        });
      });

      // Mac card shrinks as you scroll past, simulating upload to cloud
      gsap.to(".mac", {
        scale: 0.6, autoAlpha: 0.3, borderRadius: "50%",
        ease: "none",
        scrollTrigger: {
          trigger: ".flow",
          start: "top 20%",
          end: "bottom top",
          scrub: 0.8,
        },
      });
    }, section);
    return () => ctx.revert();
  });
</script>

<section class="cloud" id="cloud" bind:this={section}>
  <div class="wrap">
    <header use:reveal>
      <span class="badge" data-stagger>Paid plans</span>
      <h2 data-stagger>{pricing.cloud.title}.</h2>
      <p data-stagger>{pricing.cloud.text}</p>
    </header>

    <div class="flow">
      <div class="mac">
        <span class="label">Your computer</span>
        <ul>
          <li><span class="ok">✓</span>0122_D.MP4 <em>verified</em></li>
          <li><span class="ok">✓</span>0093_D.MP4 <em>verified</em></li>
          <li><span class="ok">✓</span>0085_D.MP4 <em>verified</em></li>
        </ul>
      </div>
      <div class="wires" aria-hidden="true">
        {#each targets as _, i}<span class="wire" style="--i:{i}"><i></i><i></i><i></i></span>{/each}
      </div>
      <ul class="dest">
        {#each targets as t}
          <li><strong>{t.name}</strong><span>{t.sub}</span><em class="saved">Saved once</em></li>
        {/each}
      </ul>
    </div>
  </div>
</section>

<style>
  .cloud {
    --c-bg: #0b0c0e; --c-card: #16181c; --c-line: #2a2e34; --c-text: #f2f3f5; --c-muted: #9aa0a8;
    background: radial-gradient(80% 60% at 50% 0%, #3a0f0c 0%, var(--c-bg) 60%);
    color: var(--c-text); padding-block: 64px; overflow: hidden;
  }
  header { display: grid; gap: 14px; justify-items: center; text-align: center; margin-bottom: 36px; }
  .badge { font: 600 12px var(--font); letter-spacing: 0.06em; text-transform: uppercase; color: #ff6b5e; }
  h2 { font-size: clamp(32px, 5vw, 60px); font-weight: 700; letter-spacing: -0.035em; max-width: 18ch; }
  header p { color: var(--c-muted); font-size: 18px; max-width: 62ch; }

  .flow { display: grid; grid-template-columns: 1fr 0.8fr 1fr; align-items: center; gap: 0; }
  .mac, .dest li { background: var(--c-card); border: 1px solid var(--c-line); border-radius: 20px; transition: border-color 0.4s; }
  .mac:hover { border-color: #4cc38a; }
  .dest li:hover { border-color: #4a3020; }
  .mac { padding: 20px; display: grid; gap: 12px; }
  .label { color: var(--c-muted); font-size: 13px; }
  .mac ul { list-style: none; margin: 0; padding: 0; display: grid; gap: 8px; }
  .mac li { font: 13px var(--mono); display: flex; align-items: center; gap: 10px; }
  .mac em { margin-left: auto; font-style: normal; color: var(--c-muted); font-family: var(--font); font-size: 12px; }
  .ok { width: 18px; height: 18px; border-radius: 50%; background: #4cc38a; color: #0b0c0e; display: grid; place-items: center; font-size: 10px; flex: none; }

  .wires { display: grid; gap: 54px; padding-inline: 8px; }
  .wire { position: relative; height: 2px; background: linear-gradient(90deg, var(--c-line), #5a2420); border-radius: 2px; transform: rotate(calc((var(--i) - 1) * 14deg)); }
  .wire i {
    position: absolute; top: -3px; left: 0; width: 8px; height: 8px; border-radius: 50%; background: #ff5a4e;
    box-shadow: 0 0 12px #ff5a4e; animation: travel 2.4s linear infinite; animation-delay: calc(var(--i) * 0.3s);
  }
  .wire i:nth-child(2) { animation-delay: calc(var(--i) * 0.3s + 0.8s); }
  .wire i:nth-child(3) { animation-delay: calc(var(--i) * 0.3s + 1.6s); }
  @keyframes travel { from { left: 0; opacity: 0; } 15% { opacity: 1; } 85% { opacity: 1; } to { left: calc(100% - 8px); opacity: 0; } }

  .dest { list-style: none; margin: 0; padding: 0; display: grid; gap: 14px; }
  .dest li { padding: 16px 18px; display: grid; grid-template-columns: 1fr auto; gap: 2px 12px; will-change: transform; }
  .dest strong { font-size: 15px; }
  .dest span { color: var(--c-muted); font-size: 13px; grid-column: 1; }
  .saved { grid-row: 1 / span 2; grid-column: 2; align-self: center; font: 600 11.5px var(--font); font-style: normal; color: #4cc38a; background: rgb(76 195 138 / 0.12); padding: 5px 10px; border-radius: 999px; will-change: transform; }

  @media (max-width: 820px) {
    .flow { grid-template-columns: 1fr; gap: 20px; }
    .wires { grid-template-columns: repeat(3, 1fr); gap: 20px; height: 60px; padding: 0 30px; }
    .wire { width: 2px; height: 100%; transform: none; justify-self: center; background: linear-gradient(180deg, var(--c-line), #5a2420); }
    .wire i { left: -3px; animation-name: drop; }
    @keyframes drop { from { top: 0; opacity: 0; } 15% { opacity: 1; } 85% { opacity: 1; } to { top: calc(100% - 8px); opacity: 0; } }
  }
</style>
