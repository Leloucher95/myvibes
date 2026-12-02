<script lang="ts">
  import { Play, Pause, SkipBack, SkipForward, X, Minimize2, Maximize2, RotateCcw, Volume2, PanelLeft, PanelRight } from "@lucide/svelte";
  import IconButton from "./ui/IconButton.svelte";
  import Button from "./ui/Button.svelte";
  import Slider from "./ui/Slider.svelte";
  import Cover from "./Cover.svelte";
  import SeekBar from "./SeekBar.svelte";
  import Visualizer from "./Visualizer.svelte";
  import LyricsView from "./LyricsView.svelte";
  import TrackList from "./TrackList.svelte";
  import { player } from "./api";
  import { ps, queue } from "./player.svelte";
  import { lib, type Track } from "./library.svelte";
  import { formatTime } from "./format";
  import { frosted } from "./frost.svelte";
  import { imm, closeImmersive, toggleFullscreen, toggleZone, setWidth, resetLayout } from "./immersive.svelte";

  let tab = $state<"queue" | "library">("queue");
  let query = $state("");
  let tracks = $state<Track[]>([]);
  let idle = $state(false);
  let idleTimer: ReturnType<typeof setTimeout> | undefined;
  let topbar: HTMLDivElement | undefined = $state();

  // Focus moves into the overlay (the app behind it is inert while it is open).
  $effect(() => {
    topbar?.querySelector<HTMLElement>("button")?.focus();
  });

  // Library search, debounced.
  $effect(() => {
    if (tab !== "library") return;
    const q = query;
    const t = setTimeout(async () => (tracks = await lib.tracks({ query: q })), 300);
    return () => clearTimeout(t);
  });

  // The top bar fades after 3 s without pointer movement; it comes back on movement or focus.
  function wake() {
    idle = false;
    clearTimeout(idleTimer);
    idleTimer = setTimeout(() => (idle = true), 3000);
  }
  $effect(() => {
    wake();
    return () => clearTimeout(idleTimer);
  });

  function onKey(e: KeyboardEvent) {
    // Esc leaves, unless a dialog (lyrics picker…) is open: it closes that first.
    if (e.key === "Escape" && !document.querySelector('[role="dialog"]')) {
      e.preventDefault();
      closeImmersive();
    }
  }

  // Splitters: pointer drag or ←/→ (16 px).
  function drag(z: "left" | "right", e: PointerEvent) {
    const el = e.currentTarget as HTMLElement;
    el.setPointerCapture(e.pointerId);
    const move = (ev: PointerEvent) => setWidth(z, z === "left" ? ev.clientX : innerWidth - ev.clientX);
    const up = () => {
      el.removeEventListener("pointermove", move);
      el.removeEventListener("pointerup", up);
    };
    el.addEventListener("pointermove", move);
    el.addEventListener("pointerup", up);
  }
  function nudge(z: "left" | "right", e: KeyboardEvent) {
    if (e.key !== "ArrowLeft" && e.key !== "ArrowRight") return;
    e.preventDefault();
    const grow = (e.key === "ArrowRight") === (z === "left");
    setWidth(z, imm.shown[z].width + (grow ? 16 : -16));
  }

  const hasTrack = $derived(ps.current !== null);
</script>

<svelte:window onkeydown={onKey} onpointermove={wake} />

<div class="imm" role="region" aria-label="Mode immersif">
  <div class="topbar" class:idle onfocusin={wake} bind:this={topbar}>
    <div class="group" role="group" aria-label="Zones">
      <IconButton label="Bibliothèque et file" active={imm.shown.left.visible} onclick={() => toggleZone("left")}><PanelLeft size={18} /></IconButton>
      <IconButton label="Paroles" active={imm.shown.right.visible} onclick={() => toggleZone("right")}><PanelRight size={18} /></IconButton>
      <Button variant="ghost" onclick={resetLayout}><RotateCcw size={14} /> Disposition par défaut</Button>
    </div>
    <div class="group">
      <IconButton label={imm.fullscreen ? "Quitter le plein écran" : "Plein écran"} onclick={toggleFullscreen}>
        {#if imm.fullscreen}<Minimize2 size={18} />{:else}<Maximize2 size={18} />{/if}
      </IconButton>
      <IconButton label="Quitter le mode immersif (Échap)" onclick={closeImmersive}><X size={18} /></IconButton>
    </div>
  </div>

  <div class="zones">
    {#if imm.shown.left.visible}
      <section class="panel left" style:width="{imm.shown.left.width}px" aria-label="Bibliothèque et file d'attente" use:frosted>
        <div class="ztabs" role="tablist">
          <button role="tab" aria-selected={tab === "queue"} onclick={() => (tab = "queue")}>File d'attente</button>
          <button role="tab" aria-selected={tab === "library"} onclick={() => (tab = "library")}>Bibliothèque</button>
        </div>
        {#if tab === "queue"}
          <ol class="queue">
            {#each queue.items as item, i (i + item.path)}
              <li>
                <button class:current={i === queue.index} aria-current={i === queue.index ? "true" : undefined} onclick={() => player({ type: "jump", index: i })}>
                  <span class="t ellipsis">{item.title}</span>
                  <span class="a dim ellipsis">{item.artist} · {formatTime(item.duration)}</span>
                </button>
              </li>
            {:else}
              <li class="dim">La file est vide.</li>
            {/each}
          </ol>
        {:else}
          <input type="search" bind:value={query} placeholder="Rechercher" aria-label="Rechercher dans la bibliothèque" />
          <div class="list"><TrackList {tracks} label="Résultats de la bibliothèque" /></div>
        {/if}
      </section>
      <!-- A focusable separator is the WAI-ARIA "window splitter" pattern (keyboard-resizable). -->
      <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
      <div class="split" role="separator" aria-orientation="vertical" aria-label="Largeur de la bibliothèque" aria-valuenow={imm.shown.left.width} aria-valuemin={220} aria-valuemax={560} tabindex="0" onpointerdown={(e) => drag("left", e)} onkeydown={(e) => nudge("left", e)}></div>
    {/if}

    <section class="center" aria-label="Lecture en cours" use:frosted>
      {#if ps.current}
        <div class="now">
          <Cover path={ps.current.cover} size={220} alt="" />
          <div class="meta">
            <h1 class="ellipsis">{ps.current.title}</h1>
            <p class="artist ellipsis">{ps.current.artist}</p>
            {#if ps.current.album}<p class="dim ellipsis">{ps.current.album}</p>{/if}
          </div>
        </div>
      {:else}
        <p class="dim">Aucune lecture en cours.</p>
      {/if}
      <div class="controls">
        <IconButton label="Précédent" disabled={!hasTrack} onclick={() => player({ type: "prev" })}><SkipBack size={22} /></IconButton>
        <IconButton size="l" label={ps.status === "playing" ? "Pause" : "Lecture"} disabled={!hasTrack} onclick={() => player({ type: "toggle" })}>
          {#if ps.status === "playing"}<Pause size={26} />{:else}<Play size={26} />{/if}
        </IconButton>
        <IconButton label="Suivant" disabled={!hasTrack} onclick={() => player({ type: "next" })}><SkipForward size={22} /></IconButton>
      </div>
      <div class="seekwrap"><SeekBar /></div>
      <div class="volume"><Volume2 size={16} aria-hidden="true" /><Slider label="Volume" value={ps.volume} valueText="{Math.round(ps.volume * 100)} %" oninput={(v) => player({ type: "volume", value: v })} /></div>
      <div class="viz"><Visualizer /></div>
    </section>

    {#if imm.shown.right.visible}
      <!-- A focusable separator is the WAI-ARIA "window splitter" pattern (keyboard-resizable). -->
      <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
      <div class="split" role="separator" aria-orientation="vertical" aria-label="Largeur des paroles" aria-valuenow={imm.shown.right.width} aria-valuemin={220} aria-valuemax={560} tabindex="0" onpointerdown={(e) => drag("right", e)} onkeydown={(e) => nudge("right", e)}></div>
      <section class="panel right" style:width="{imm.shown.right.width}px" aria-label="Paroles" use:frosted>
        <h2>Paroles</h2>
        <LyricsView size="l" />
      </section>
    {/if}
  </div>
</div>

<style>
  .imm { position: fixed; inset: 0; z-index: 40; display: flex; flex-direction: column; gap: var(--space-2); padding: var(--space-3); background: color-mix(in srgb, var(--c-bg) 35%, transparent); }
  .topbar { display: flex; justify-content: space-between; align-items: center; gap: var(--space-2); transition: opacity var(--dur-med) ease-out; }
  .topbar.idle:not(:focus-within) { opacity: 0.15; }
  .group { display: flex; align-items: center; gap: var(--space-1); }
  .zones { flex: 1; min-height: 0; display: flex; gap: 0; }
  .panel, .center {
    background: var(--surface);
    background-image: var(--panel-overlay);
    border: 1px solid var(--c-border);
    border-radius: var(--radius-l);
    box-shadow: var(--shadow), var(--edge);
    min-height: 0;
    display: flex;
    flex-direction: column;
  }
  .panel { flex: none; padding: var(--space-3) 0; }
  .center { flex: 1; min-width: 0; align-items: center; justify-content: center; gap: var(--space-4); padding: var(--space-5) var(--space-6); }
  .split { flex: none; width: 12px; cursor: col-resize; border-radius: var(--radius-s); }
  .split:hover, .split:focus-visible { background: color-mix(in srgb, var(--c-accent) 30%, transparent); }
  .ztabs { display: flex; flex: none; gap: var(--space-1); padding: 0 var(--space-3) var(--space-2); }
  .ztabs button { flex: 1; min-height: 36px; border: 0; border-radius: var(--radius-s); background: none; color: var(--c-text-dim); font: inherit; cursor: pointer; }
  .ztabs button[aria-selected="true"] { background: var(--surface-2); color: var(--c-text); font-weight: 600; }
  .queue { list-style: none; margin: 0; padding: 0 var(--space-2); overflow: auto; flex: 1; }
  .queue button { width: 100%; display: flex; flex-direction: column; text-align: left; padding: var(--space-2); border: 0; border-radius: var(--radius-s); background: none; color: var(--c-text); font: inherit; cursor: pointer; transition: background-color var(--dur-fast) ease-out; }
  .queue button:hover { background: var(--surface-2); }
  .queue button.current .t { color: var(--on-glass-accent); font-weight: 600; }
  .a { font-size: calc(var(--font-size-base) * 12 / 14); }
  .left input { margin: 0 var(--space-3) var(--space-2); }
  .list { flex: 1; min-height: 0; padding: 0 var(--space-2); }
  .right h2 { font-size: calc(var(--font-size-base) * 16 / 14); padding: 0 var(--space-4) var(--space-2); margin: 0; }
  /* Cover above the text: the centre column is often narrow. */
  .now { display: flex; flex-direction: column; align-items: center; gap: var(--space-3); max-width: 100%; text-align: center; }
  .meta { min-width: 0; max-width: 100%; }
  .meta h1 { font-family: var(--font-display); font-size: calc(var(--font-size-base) * 30 / 14); margin: 0 0 var(--space-1); }
  .meta p { margin: 0; }
  .artist { font-size: calc(var(--font-size-base) * 18 / 14); }
  .controls { display: flex; align-items: center; gap: var(--space-3); }
  .seekwrap { width: min(560px, 100%); }
  .volume { width: 180px; display: flex; align-items: center; gap: var(--space-2); color: var(--on-glass-dim); }
  .volume :global(.slider) { flex: 1; min-width: 0; }
  .viz { width: 100%; flex: 1; min-height: 80px; max-height: 220px; }
</style>
