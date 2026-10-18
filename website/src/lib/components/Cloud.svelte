<script>
  import { onMount } from "svelte";
  import { pricing } from "../content.js";
  import { gsap, ScrollTrigger, reveal, reduced } from "../motion.js";

  const targets = [
    { name: "NAS or any folder", sub: "SMB, external drive", icon: "folder" },
    { name: "Nextcloud · WebDAV", sub: "your own server", icon: "server" },
    { name: "S3 · R2 · MinIO", sub: "any S3-compatible bucket", icon: "bucket" },
  ];

  let section;
  let canvas;
  let animId;

  function drawParticles(ctx, w, h, particles, time) {
    ctx.clearRect(0, 0, w, h);

    for (const p of particles) {
      const progress = ((time * p.speed + p.offset) % 1);
      const x = p.x0 + (p.x1 - p.x0) * progress;
      const y = p.y0 + (p.y1 - p.y0) * progress;
      const alpha = Math.sin(progress * Math.PI) * 0.9;
      const r = p.r * (0.6 + 0.4 * Math.sin(progress * Math.PI));
      ctx.beginPath();
      ctx.arc(x, y, r, 0, Math.PI * 2);
      ctx.fillStyle = `rgba(${p.color}, ${alpha})`;
      ctx.fill();
      if (r > 2) {
        ctx.beginPath();
        ctx.arc(x, y, r * 2.5, 0, Math.PI * 2);
        ctx.fillStyle = `rgba(${p.color}, ${alpha * 0.15})`;
        ctx.fill();
      }
    }
  }

  onMount(() => {
    if (!canvas) return;
    const ctx = canvas.getContext("2d");
    let dpr = window.devicePixelRatio || 1;

    function resize() {
      const rect = canvas.getBoundingClientRect();
      canvas.width = rect.width * dpr;
      canvas.height = rect.height * dpr;
      ctx.scale(dpr, dpr);
    }
    resize();

    const w = () => canvas.getBoundingClientRect().width;
    const h = () => canvas.getBoundingClientRect().height;

    const particles = [];
    const colors = ["255, 90, 78", "255, 140, 120", "76, 195, 138", "255, 200, 80"];

    function buildParticles() {
      particles.length = 0;
      const cw = w(), ch = h();
      const cx = cw * 0.18;
      const cy = ch * 0.5;
      for (let t = 0; t < 3; t++) {
        const tx = cw * 0.82;
        const ty = ch * (0.2 + t * 0.3);
        for (let i = 0; i < 8; i++) {
          particles.push({
            x0: cx + (Math.random() - 0.5) * 20,
            y0: cy + (Math.random() - 0.5) * 40,
            x1: tx + (Math.random() - 0.5) * 20,
            y1: ty + (Math.random() - 0.5) * 20,
            speed: 0.15 + Math.random() * 0.12,
            offset: Math.random(),
            r: 2 + Math.random() * 3,
            color: colors[Math.floor(Math.random() * colors.length)],
          });
        }
      }
    }
    buildParticles();

    let start = performance.now();
    function loop(now) {
      const time = (now - start) / 1000;
      const rect = canvas.getBoundingClientRect();
      drawParticles(ctx, rect.width, rect.height, particles, time);
      animId = requestAnimationFrame(loop);
    }

    const observer = new IntersectionObserver(([e]) => {
      if (e.isIntersecting) {
        start = performance.now();
        animId = requestAnimationFrame(loop);
      } else {
        cancelAnimationFrame(animId);
      }
    }, { threshold: 0.1 });
    observer.observe(canvas);

    window.addEventListener("resize", () => {
      dpr = window.devicePixelRatio || 1;
      resize();
      buildParticles();
    });

    if (reduced()) return () => { cancelAnimationFrame(animId); observer.disconnect(); };

    const ctx2 = gsap.context(() => {
      gsap.from(".cloud-source", {
        x: -80, autoAlpha: 0, duration: 1.1, ease: "power3.out",
        scrollTrigger: { trigger: ".cloud-flow", start: "top 82%", once: true },
      });

      gsap.utils.toArray(".cloud-dest").forEach((card, i) => {
        gsap.from(card, {
          x: 60, autoAlpha: 0, duration: 0.9,
          delay: 0.3 + i * 0.15, ease: "power3.out",
          scrollTrigger: { trigger: ".cloud-flow", start: "top 78%", once: true },
        });
      });

      gsap.utils.toArray(".saved").forEach((badge, i) => {
        gsap.from(badge, {
          scale: 0, autoAlpha: 0, duration: 0.5,
          delay: 0.8 + i * 0.12, ease: "back.out(2.5)",
          scrollTrigger: { trigger: ".cloud-flow", start: "top 78%", once: true },
        });
      });

      gsap.utils.toArray(".cloud-dest").forEach((card, i) => {
        gsap.to(card, {
          y: -3 - i * 1.5, duration: 2.6 + i * 0.4, ease: "sine.inOut",
          repeat: -1, yoyo: true, delay: i * 0.5,
        });
      });
    }, section);

    return () => { cancelAnimationFrame(animId); observer.disconnect(); ctx2.revert(); };
  });
</script>

<section class="cloud" id="cloud" bind:this={section}>
  <div class="wrap">
    <header use:reveal>
      <span class="badge" data-stagger>Paid plans</span>
      <h2 data-stagger>{pricing.cloud.title}.</h2>
      <p class="sub" data-stagger>{pricing.cloud.text}</p>
    </header>

    <div class="cloud-flow">
      <canvas class="particle-canvas" bind:this={canvas} aria-hidden="true"></canvas>

      <div class="cloud-source">
        <div class="source-icon" aria-hidden="true">
          <svg viewBox="0 0 48 48" width="32" height="32"><rect x="6" y="10" width="36" height="26" rx="4" fill="none" stroke="currentColor" stroke-width="2.5"/><path d="M18 36h12" stroke="currentColor" stroke-width="2.5" stroke-linecap="round"/><path d="M24 36v4" stroke="currentColor" stroke-width="2.5" stroke-linecap="round"/></svg>
        </div>
        <span class="source-label">Your computer</span>
        <ul class="file-list">
          <li><span class="check-icon">&#10003;</span><code>0122_D.MP4</code><em>verified</em></li>
          <li><span class="check-icon">&#10003;</span><code>0093_D.MP4</code><em>verified</em></li>
          <li><span class="check-icon">&#10003;</span><code>0085_D.MP4</code><em>verified</em></li>
        </ul>
      </div>

      <ul class="cloud-targets">
        {#each targets as t, i}
          <li class="cloud-dest">
            <div class="dest-icon" aria-hidden="true">
              {#if t.icon === "folder"}
                <svg viewBox="0 0 28 28" width="22" height="22"><path d="M3 8a3 3 0 0 1 3-3h5l3 3h8a3 3 0 0 1 3 3v10a3 3 0 0 1-3 3H6a3 3 0 0 1-3-3Z" fill="none" stroke="currentColor" stroke-width="1.8"/></svg>
              {:else if t.icon === "server"}
                <svg viewBox="0 0 28 28" width="22" height="22"><rect x="4" y="4" width="20" height="8" rx="2" fill="none" stroke="currentColor" stroke-width="1.8"/><rect x="4" y="16" width="20" height="8" rx="2" fill="none" stroke="currentColor" stroke-width="1.8"/><circle cx="19" cy="8" r="1.5" fill="currentColor"/><circle cx="19" cy="20" r="1.5" fill="currentColor"/></svg>
              {:else}
                <svg viewBox="0 0 28 28" width="22" height="22"><path d="M6 20c0 2 2 4 8 4s8-2 8-4V8c0-2-2-4-8-4S6 6 6 8Z" fill="none" stroke="currentColor" stroke-width="1.8"/><ellipse cx="14" cy="8" rx="8" ry="4" fill="none" stroke="currentColor" stroke-width="1.8"/></svg>
              {/if}
            </div>
            <div class="dest-text">
              <strong>{t.name}</strong>
              <span>{t.sub}</span>
            </div>
            <em class="saved">Saved once</em>
          </li>
        {/each}
      </ul>
    </div>
  </div>
</section>

<style>
  .cloud {
    --c-bg: #0b0c0e; --c-card: #16181c; --c-line: #2a2e34; --c-text: #f2f3f5; --c-muted: #9aa0a8;
    background: radial-gradient(80% 60% at 50% 0%, #3a0f0c 0%, var(--c-bg) 60%);
    color: var(--c-text); padding-block: 72px; overflow: hidden;
  }
  header { display: grid; gap: 14px; justify-items: center; text-align: center; margin-bottom: 48px; }
  .badge { font: 600 12px var(--font); letter-spacing: 0.06em; text-transform: uppercase; color: #ff6b5e; }
  h2 { font-size: clamp(32px, 5vw, 60px); font-weight: 700; letter-spacing: -0.035em; max-width: 18ch; }
  .sub { color: var(--c-muted); font-size: 18px; max-width: 62ch; }

  .cloud-flow { position: relative; display: grid; grid-template-columns: 1fr 1fr; gap: 48px; align-items: center; min-height: 320px; }
  .particle-canvas { position: absolute; inset: 0; width: 100%; height: 100%; pointer-events: none; z-index: 0; }

  .cloud-source { position: relative; z-index: 1; background: var(--c-card); border: 1px solid var(--c-line); border-radius: 20px; padding: 24px; display: grid; gap: 16px; max-width: 320px; transition: border-color 0.4s; }
  .cloud-source:hover { border-color: #4cc38a; }

  .source-icon { color: var(--c-muted); }
  .source-label { font: 600 14px var(--font); color: var(--c-muted); letter-spacing: 0.02em; text-transform: uppercase; }

  .file-list { list-style: none; margin: 0; padding: 0; display: grid; gap: 10px; }
  .file-list li { font-size: 13px; display: flex; align-items: center; gap: 10px; }
  .file-list code { font: 13px var(--mono); flex: 1; }
  .file-list em { font-style: normal; color: var(--c-muted); font-size: 12px; }
  .check-icon { width: 20px; height: 20px; border-radius: 50%; background: #4cc38a; color: #0b0c0e; display: grid; place-items: center; font-size: 11px; font-weight: 700; flex: none; }

  .cloud-targets { list-style: none; margin: 0; padding: 0; display: grid; gap: 16px; position: relative; z-index: 1; justify-self: end; max-width: 360px; width: 100%; }

  .cloud-dest {
    background: var(--c-card); border: 1px solid var(--c-line); border-radius: 18px;
    padding: 18px 20px; display: grid; grid-template-columns: auto 1fr auto; gap: 14px; align-items: center;
    will-change: transform; transition: border-color 0.4s, box-shadow 0.4s;
  }
  .cloud-dest:hover { border-color: #4a3020; box-shadow: 0 8px 32px -8px rgb(255 90 78 / 0.15); }

  .dest-icon { color: var(--c-muted); display: grid; place-items: center; width: 36px; height: 36px; background: rgb(255 255 255 / 0.04); border-radius: 10px; }
  .dest-text { display: grid; gap: 2px; }
  .dest-text strong { font-size: 15px; font-weight: 600; }
  .dest-text span { color: var(--c-muted); font-size: 13px; }
  .saved { font: 600 11.5px var(--font); font-style: normal; color: #4cc38a; background: rgb(76 195 138 / 0.12); padding: 5px 12px; border-radius: 999px; white-space: nowrap; will-change: transform; }

  @media (max-width: 820px) {
    .cloud-flow { grid-template-columns: 1fr; gap: 32px; justify-items: center; }
    .cloud-source { max-width: 100%; }
    .cloud-targets { max-width: 100%; justify-self: center; }
  }
</style>
