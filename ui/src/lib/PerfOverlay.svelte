<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { X } from "@lucide/svelte";
  import IconButton from "./ui/IconButton.svelte";
  import { look, fxNow, PROFILES } from "./appearance.svelte";
  import { ui } from "./uiState.svelte";

  interface PerfSample { cpuPercent: number; memoryMb: number; processes: number }

  let sample = $state<PerfSample | null>(null);
  let error = $state("");
  let uiFps = $state(0);
  let hidden = $state(document.hidden);

  const fx = $derived(fxNow());
  const fmt = (n: number, d = 1) => n.toLocaleString("fr-FR", { maximumFractionDigits: d, minimumFractionDigits: d });

  // Everything stops while the window is hidden: measuring must not cost anything then.
  $effect(() => {
    const onVis = () => (hidden = document.hidden);
    document.addEventListener("visibilitychange", onVis);
    return () => document.removeEventListener("visibilitychange", onVis);
  });

  $effect(() => {
    if (hidden) return;
    let alive = true;
    const tick = async () => {
      try {
        const s = await invoke<PerfSample>("perf_sample");
        if (alive) sample = s;
      } catch (e) {
        error = String(e);
      }
    };
    tick();
    const id = setInterval(tick, 2000);
    return () => {
      alive = false;
      clearInterval(id);
    };
  });

  // Interface frame rate, counted only while this panel is open.
  $effect(() => {
    if (hidden) return;
    let raf = 0;
    let frames = 0;
    let start = performance.now();
    const loop = (now: number) => {
      frames++;
      if (now - start >= 1000) {
        uiFps = Math.round((frames * 1000) / (now - start));
        frames = 0;
        start = now;
      }
      raf = requestAnimationFrame(loop);
    };
    raf = requestAnimationFrame(loop);
    return () => cancelAnimationFrame(raf);
  });
</script>

<div class="perf" role="status" aria-label="Mesures de performance">
  <header>
    <strong>Mesures</strong>
    <IconButton size="s" label="Fermer les mesures (Ctrl+Maj+M)" onclick={() => (ui.perfOpen = false)}><X size={14} /></IconButton>
  </header>
  {#if error}
    <p class="err">{error}</p>
  {:else if sample}
    <p>Processeur : {fmt(sample.cpuPercent)} % <span class="dim">(toute la machine)</span></p>
    <p>Mémoire : {fmt(sample.memoryMb, 0)} Mo <span class="dim">(Myvibes et ses {sample.processes} processus)</span></p>
  {:else}
    <p class="dim">Première mesure…</p>
  {/if}
  <p>Interface : {uiFps} images/s</p>
  <p>Arrière-plan : {fx.animate ? `${look.bgFps} images/s (cible ${fx.fps})` : "fixe"}</p>
  <p>Profil : {PROFILES.find((p) => p.id === look.profile)?.label} · effets réduits : {look.degrade}</p>
  <p class="dim small">La carte graphique n'est pas mesurée : aucune valeur fiable n'est disponible.</p>
</div>

<style>
  .perf {
    position: fixed;
    right: var(--space-4);
    top: calc(var(--space-4) * 3);
    z-index: 70;
    min-width: 260px;
    padding: var(--space-3);
    background: var(--c-surface);
    border: 1px solid var(--c-border);
    border-radius: var(--radius-m);
    box-shadow: var(--shadow);
    font-size: 12px;
    font-variant-numeric: tabular-nums;
  }
  header { display: flex; align-items: center; justify-content: space-between; margin-bottom: var(--space-1); }
  p { margin: 2px 0; }
  .small { font-size: 11px; }
  .err { color: var(--c-danger); }
</style>
