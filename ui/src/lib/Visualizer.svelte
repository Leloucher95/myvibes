<script lang="ts">
  import { onMount } from "svelte";
  import { on, player } from "./api";
  import { ps } from "./player.svelte";
  import { look } from "./appearance.svelte";

  // Bars come from the real audio signal (FFT computed in Rust). Nothing is drawn when nothing plays.
  let canvas = $state<HTMLCanvasElement>();
  let bands: number[] = [];
  let peaks: number[] = [];

  function draw() {
    const c = canvas;
    const ctx = c?.getContext("2d");
    if (!c || !ctx) return;
    const w = (c.width = c.clientWidth);
    const h = (c.height = c.clientHeight);
    ctx.clearRect(0, 0, w, h);
    if (!bands.length) return;
    const cs = getComputedStyle(document.documentElement);
    const accent = cs.getPropertyValue("--c-accent").trim() || "#8b6cff";
    const dim = cs.getPropertyValue("--c-text-dim").trim() || "#999";
    const n = bands.length;
    const gap = 2;
    const bw = (w - gap * (n - 1)) / n;
    ctx.fillStyle = accent;
    bands.forEach((v, i) => {
      const bh = Math.max(2, v * h);
      ctx.fillRect(i * (bw + gap), h - bh, bw, bh);
    });
    ctx.fillStyle = dim;
    peaks.forEach((v, i) => ctx.fillRect(i * (bw + gap), h - Math.max(2, v * h) - 3, bw, 2));
  }

  onMount(() => {
    const un = on<{ bands: number[] } | null>("player://analysis", (f) => {
      const b = (bands = f?.bands ?? []);
      peaks = b.map((v, i) => Math.max(v, (peaks[i] ?? 0) - 0.015));
      requestAnimationFrame(draw);
    });
    // Ask Rust for the spectrum only while a visualizer is on screen.
    player({ type: "analysis", on: true });
    return () => {
      un.then((f) => f());
      player({ type: "analysis", on: false });
    };
  });

  $effect(() => {
    if (ps.status !== "playing") {
      bands = [];
      peaks = [];
      draw();
    }
  });
</script>

<div class="viz">
  {#if look.profile === "eco"}
    <p class="dim">Visualiseur désactivé en profil Économie.</p>
  {:else}
    <canvas bind:this={canvas} aria-label="Visualiseur du signal audio"></canvas>
    {#if ps.status !== "playing"}<p class="dim idle">Le visualiseur s'anime pendant la lecture.</p>{/if}
  {/if}
</div>

<style>
  .viz { position: relative; width: 100%; height: 100%; min-height: 80px; display: grid; place-items: center; }
  canvas { width: 100%; height: 100%; display: block; }
  .idle { position: absolute; font-size: 12px; }
</style>
