<script lang="ts">
  import { onMount } from "svelte";
  import { ps } from "./player.svelte";
  import { look, fxNow, currentLook } from "./appearance.svelte";
  import { watchAnalysis, type Frame } from "./viz/analysis";
  import { draw, newState } from "./viz/draw";
  import { ease, resample } from "./viz/math";
  import { DETAIL, effectiveViz, shownStyle, type VizStyle } from "./viz/settings";
  import { setViz, viz } from "./viz/store.svelte";
  import Button from "./ui/Button.svelte";

  // Everything drawn comes from frames measured by the Rust engine. No frame, no movement.
  /** A theme or a preview may impose a style; otherwise the user's setting applies. */
  let { style }: { style?: VizStyle } = $props();

  let canvas = $state<HTMLCanvasElement>();
  let reducedMotion = $state(false);
  const eff = $derived(effectiveViz({ ...viz.settings, style: style ?? shownStyle(viz.settings, currentLook().visualizer) }, { profile: look.profile, animate: fxNow().animate, reducedMotion }));

  let frame: Frame | null = null;
  let st = newState();
  let seen = 0;
  let queued = false;
  let tokens: { accent: string; dim: string; text: string; danger: string; font: string } | null = null;

  function onFrame(f: Frame | null) {
    if (!f || eff.paused) {
      frame = null;
      st = newState();
    } else {
      if (seen++ % eff.every) return;
      const d = DETAIL[eff.detail];
      const r = viz.settings.reactivity;
      const one = (prev: number | undefined, next: number) => ease(prev === undefined ? [] : [prev], [next], r)[0];
      frame = {
        bands: ease(frame?.bands ?? [], resample(f.bands, d.bands), r),
        wave: resample(f.wave, d.wave),
        level: one(frame?.level, f.level),
        peak: f.peak,
        bass: one(frame?.bass, f.bass),
        mid: one(frame?.mid, f.mid),
        treble: one(frame?.treble, f.treble),
      };
    }
    if (!queued) {
      queued = true;
      requestAnimationFrame(paint);
    }
  }

  function paint() {
    queued = false;
    const c = canvas;
    const ctx = c?.getContext("2d");
    if (!c || !ctx) return;
    const dpr = Math.min(devicePixelRatio || 1, 2);
    const [w, h] = [c.clientWidth, c.clientHeight];
    if (c.width !== Math.round(w * dpr) || c.height !== Math.round(h * dpr)) {
      c.width = Math.round(w * dpr);
      c.height = Math.round(h * dpr);
    }
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    ctx.clearRect(0, 0, w, h);
    if (!frame) return;
    // Theme colours are re-read about once a second: a theme change shows up without a reload.
    if (!tokens || seen % 30 === 0) {
      const cs = getComputedStyle(document.documentElement);
      const t = (name: string) => cs.getPropertyValue(name).trim();
      tokens = { accent: t("--c-accent"), dim: t("--c-text-dim"), text: t("--c-text"), danger: t("--c-danger"), font: t("--font-ui") };
    }
    const s = viz.settings;
    draw(ctx, frame, w, h, { style: eff.style, detail: eff.detail, intensity: s.intensity, speed: s.speed, size: s.size, colors: s.colors, a: s.colorA, b: s.colorB, ...tokens }, st);
  }

  onMount(() => {
    const mq = matchMedia("(prefers-reduced-motion: reduce)");
    const sync = () => (reducedMotion = mq.matches);
    sync();
    mq.addEventListener("change", sync);
    const stop = watchAnalysis(onFrame);
    return () => {
      mq.removeEventListener("change", sync);
      stop();
    };
  });

  // A change of style starts from a clean state (no particles or peaks left from the previous one).
  // (a primitive: `eff` is a new object each time any setting changes)
  const drawnStyle = $derived(eff.style);
  $effect(() => {
    void drawnStyle;
    st = newState();
  });

  $effect(() => {
    if (ps.status !== "playing") onFrame(null);
  });
</script>

<div class="viz">
  {#if eff.paused}
    <div class="idle paused">
      <p class="dim">Animations réduites dans Windows : visualiseur en pause.</p>
      <span title="Animations réduites dans Windows : visualiseur en pause."><Button variant="ghost" onclick={() => setViz({ force: true })}>Animer quand même</Button></span>
    </div>
  {:else}
    <canvas bind:this={canvas} aria-label="Visualiseur du signal audio"></canvas>
    {#if ps.status !== "playing"}<p class="dim idle">Le visualiseur s'anime pendant la lecture.</p>{/if}
  {/if}
</div>

<style>
  .viz { position: relative; width: 100%; height: 100%; display: grid; place-items: center; container-type: size; }
  /* Out of the flow: a canvas has an intrinsic size that would otherwise stretch its container. */
  canvas { position: absolute; inset: 0; width: 100%; height: 100%; display: block; }
  .idle { position: absolute; margin: 0; padding: 0 var(--space-3); text-align: center; font-size: calc(var(--font-size-base) * 12 / 14); }
  .paused { display: flex; flex-direction: column; align-items: center; gap: var(--space-1); }
  .paused p { margin: 0; }
  /* A low strip has no room for the sentence: the button alone, the sentence as its tooltip. */
  @container (max-height: 76px) {
    .paused p, p.idle { display: none; }
  }
</style>
