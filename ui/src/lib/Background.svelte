<script lang="ts">
  import { look, active, degradeOnce, fxNow } from "./appearance.svelte";
  import { resolveScene, sceneState, pickLayer, isRealPlayError, coverBackdrop } from "./scene.svelte";
  import { ps } from "./player.svelte";
  import { win } from "./windowState.svelte";
  import { fileSrc } from "./api";

  // The background is its own layer: chosen independently of the theme (Réglages › Arrière-plan).
  const resolved = $derived(resolveScene(sceneState.choice, active(), look.themes, sceneState.scenes));
  const media = $derived(fileSrc(resolved.path));
  const fallback = $derived(fileSrc(resolved.fallbackPath));
  const fx = $derived(fxNow());
  const still = $derived(!fx.animate);
  const videoOff = $derived(!fx.video);
  const fps = $derived(fx.fps);

  let canvas = $state<HTMLCanvasElement>();
  let video = $state<HTMLVideoElement>();
  const hidden = $derived(win.hidden);
  let videoFailed = $state(false);
  $effect(() => {
    void resolved.path;
    videoFailed = false;
  });
  const bg = $derived(pickLayer(resolved, { videoOff, videoFailed }));

  // Cover as background: reduced to a few pixels and stretched, so the browser's own smoothing
  // gives the soft colours. No blur filter, nothing to redraw until the track changes.
  const coverPath = $derived(coverBackdrop(sceneState.choice, ps.current?.cover));
  // The canvas is only displayed, its pixels are never read back (a local file would taint it).
  let softCanvas = $state<HTMLCanvasElement>();
  let soft = $state(false);
  $effect(() => {
    const src = fileSrc(coverPath);
    const target = softCanvas;
    if (!src || !target) return void (soft = false);
    const img = new Image();
    img.onload = () => {
      target.getContext("2d")?.drawImage(img, 0, 0, target.width, target.height);
      soft = true;
    };
    img.onerror = () => (soft = false); // unreadable cover: the theme's background stays
    img.src = src;
    return () => {
      img.onload = img.onerror = null;
    };
  });

  function css(name: string) {
    return getComputedStyle(document.documentElement).getPropertyValue(name).trim() || "#888888";
  }

  // ---------------------------------------------------------------- generated scenes
  type Scene = (ctx: CanvasRenderingContext2D, w: number, h: number, t: number, tint: string, accent: string) => void;

  const rand = (i: number) => {
    const x = Math.sin(i * 12.9898) * 43758.5453;
    return x - Math.floor(x);
  };

  const scenes: Record<string, Scene> = {
    aurora(ctx, w, h, t, tint, accent) {
      ctx.clearRect(0, 0, w, h);
      const blobs: [string, number, number, number][] = [
        [tint, 0.3, 0.35, 0.6],
        [accent, 0.75, 0.6, 0.55],
        [tint, 0.55, 0.9, 0.5],
      ];
      ctx.globalCompositeOperation = "lighter";
      blobs.forEach(([c, x, y, r], i) => {
        const cx = (x + Math.sin(t * 0.07 + i * 2) * 0.12) * w;
        const cy = (y + Math.cos(t * 0.05 + i) * 0.1) * h;
        const g = ctx.createRadialGradient(cx, cy, 0, cx, cy, r * Math.max(w, h));
        g.addColorStop(0, c + "55");
        g.addColorStop(1, c + "00");
        ctx.fillStyle = g;
        ctx.fillRect(0, 0, w, h);
      });
      ctx.globalCompositeOperation = "source-over";
    },
    particles(ctx, w, h, t, tint) {
      ctx.clearRect(0, 0, w, h);
      ctx.fillStyle = tint;
      for (let i = 0; i < 70; i++) {
        const x = ((rand(i) * w + t * (8 + rand(i + 99) * 14)) % (w + 20)) - 10;
        const y = (rand(i + 7) * h + Math.sin(t * 0.4 + i) * 12) % h;
        ctx.globalAlpha = 0.15 + rand(i + 3) * 0.45;
        ctx.beginPath();
        ctx.arc(x, y, 0.8 + rand(i + 5) * 1.8, 0, Math.PI * 2);
        ctx.fill();
      }
      ctx.globalAlpha = 1;
    },
    waves(ctx, w, h, t, tint, accent) {
      ctx.clearRect(0, 0, w, h);
      [tint, accent, tint].forEach((c, i) => {
        ctx.beginPath();
        ctx.moveTo(0, h);
        for (let x = 0; x <= w; x += 8) {
          const y = h * (0.62 + i * 0.1) + Math.sin(x * 0.006 + t * (0.25 + i * 0.1) + i) * h * 0.05;
          ctx.lineTo(x, y);
        }
        ctx.lineTo(w, h);
        ctx.closePath();
        ctx.fillStyle = c + (i === 1 ? "22" : "18");
        ctx.fill();
      });
    },
    grid(ctx, w, h, t, tint, accent) {
      ctx.clearRect(0, 0, w, h);
      const horizon = h * 0.55;
      const glow = ctx.createLinearGradient(0, horizon - h * 0.25, 0, horizon);
      glow.addColorStop(0, accent + "00");
      glow.addColorStop(1, accent + "33");
      ctx.fillStyle = glow;
      ctx.fillRect(0, horizon - h * 0.25, w, h * 0.25);
      ctx.strokeStyle = tint + "55";
      ctx.lineWidth = 1;
      for (let i = -12; i <= 12; i++) {
        ctx.beginPath();
        ctx.moveTo(w / 2 + i * 12, horizon);
        ctx.lineTo(w / 2 + i * w * 0.18, h);
        ctx.stroke();
      }
      const off = (t * 0.35) % 1;
      for (let i = 0; i < 14; i++) {
        const p = (i + off) / 14;
        const y = horizon + (h - horizon) * p * p;
        ctx.globalAlpha = p;
        ctx.beginPath();
        ctx.moveTo(0, y);
        ctx.lineTo(w, y);
        ctx.stroke();
      }
      ctx.globalAlpha = 1;
    },
    stars(ctx, w, h, t, tint) {
      ctx.clearRect(0, 0, w, h);
      for (let i = 0; i < 110; i++) {
        const tw = 0.35 + 0.65 * Math.abs(Math.sin(t * (0.3 + rand(i) * 0.9) + i));
        ctx.globalAlpha = tw * (0.3 + rand(i + 1) * 0.7);
        ctx.fillStyle = i % 9 === 0 ? tint : "#ffffff";
        ctx.fillRect(rand(i + 2) * w, rand(i + 4) * h, i % 13 === 0 ? 2 : 1, i % 13 === 0 ? 2 : 1);
      }
      ctx.globalAlpha = 1;
    },
  };

  // Animation loop: capped fps, stops when hidden, measures frames to trigger degradation.
  $effect(() => {
    const c = canvas;
    const scene = bg.type === "generated" ? scenes[bg.src] : undefined;
    if (!c || !scene) return;
    const ctx = c.getContext("2d");
    if (!ctx) return;
    // Rendered at reduced resolution and scaled up: the scenes are soft by design.
    const scale = bg.src === "aurora" || bg.src === "waves" ? 0.35 : 0.75;
    const resize = () => {
      c.width = Math.max(1, Math.floor(innerWidth * scale));
      c.height = Math.max(1, Math.floor(innerHeight * scale));
    };
    resize();
    addEventListener("resize", resize);
    const tint = bg.tint ?? css("--c-accent");
    const accent = css("--c-accent");
    const speed = Number(css("--motion-speed")) || 1;
    const draw = (now: number) => scene(ctx, c.width, c.height, (now / 1000) * speed, tint.slice(0, 7), accent.slice(0, 7));

    if (still || hidden) {
      look.bgFps = 0;
      draw(20_000);
      return () => removeEventListener("resize", resize);
    }
    let raf = 0;
    let last = 0;
    let windowStart = performance.now();
    let frames = 0;
    let slowWindows = 0;
    const budget = 1000 / fps;
    let drawTime = 0;
    const loop = (now: number) => {
      raf = requestAnimationFrame(loop);
      if (now - last < budget - 1) return;
      const t0 = performance.now();
      draw(now);
      drawTime += performance.now() - t0;
      frames++;
      last = now;
      // Every 3 s: step down once if drawing itself eats more than half the frame budget.
      // Measured on draw cost, not on frame rate: Chromium throttles frames of occluded or
      // background windows, which would look like a slow PC.
      if (now - windowStart > 3000) {
        look.bgFps = Math.round((frames * 1000) / (now - windowStart));
        const slow = !document.hidden && frames > 0 && drawTime / frames > budget * 0.5;
        drawTime = 0;
        slowWindows = slow ? slowWindows + 1 : 0;
        if (slowWindows >= 2 && look.profile === "immersif") {
          slowWindows = 0;
          degradeOnce();
        }
        windowStart = now;
        frames = 0;
      }
    };
    raf = requestAnimationFrame(loop);
    return () => {
      cancelAnimationFrame(raf);
      look.bgFps = 0;
      removeEventListener("resize", resize);
    };
  });

  // Video: paused when the window is hidden or minimised.
  $effect(() => {
    if (!video) return;
    if (hidden) video.pause();
    else
      video.play().catch((e) => {
        if (isRealPlayError(e)) videoFailed = true;
      });
  });
</script>

<div class="bg" aria-hidden="true">
  <canvas class="soft" width="24" height="24" bind:this={softCanvas} hidden={!soft}></canvas>
  {#if soft}
    <!-- the cover canvas above is the whole background -->
  {:else if bg.type === "image" && media}
    <img src={media} alt="" />
  {:else if bg.type === "video" && media}
    {#if videoOff || videoFailed}
      {#if fallback}<img src={fallback} alt="" />{/if}
    {:else}
      <video bind:this={video} src={media} autoplay muted loop playsinline onerror={() => (videoFailed = true)}></video>
    {/if}
  {:else if bg.type === "generated" && bg.src !== "none"}
    <canvas bind:this={canvas}></canvas>
  {/if}
  <div class="scrim"></div>
</div>

<style>
  .bg { position: fixed; inset: 0; z-index: -1; background: var(--c-bg); overflow: hidden; }
  img, video, canvas { position: absolute; inset: 0; width: 100%; height: 100%; object-fit: cover; }
  /* Keeps text readable over any image: the theme's background color, partly opaque. */
  .soft { image-rendering: auto; transform: scale(1.15); z-index: 0; }
  .scrim { position: absolute; inset: 0; background: color-mix(in srgb, var(--c-bg) 45%, transparent); }
</style>
