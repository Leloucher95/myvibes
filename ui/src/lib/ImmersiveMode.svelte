<script lang="ts">
  import { Play, Pause, SkipBack, SkipForward, X, Minimize2, Maximize2, RotateCcw, PanelLeft, PanelRight } from "@lucide/svelte";
  import IconButton from "./ui/IconButton.svelte";
  import Button from "./ui/Button.svelte";
  import Cover from "./Cover.svelte";
  import { coverSeed } from "./genCover";
  import SeekBar from "./SeekBar.svelte";
  import Visualizer from "./Visualizer.svelte";
  import LyricsView from "./LyricsView.svelte";
  import TrackList from "./TrackList.svelte";
  import TrackMenu, { queueEntry } from "./TrackMenu.svelte";
  import { player } from "./api";
  import { ps, queue } from "./player.svelte";
  import { lib, type Track } from "./library.svelte";
  import { formatTime } from "./format";
  import { frosted } from "./frost.svelte";
  import { imm, closeImmersive, toggleFullscreen, toggleZone, setWidth, resetLayout } from "./immersive.svelte";

  let tab = $state<"queue" | "library">("queue");
  // A narrow window shows one zone at a time, picked with tabs.
  let pane = $state<"now" | "list" | "lyrics">("now");
  const showList = $derived(imm.compact ? pane === "list" : imm.shown.left.visible);
  const showLyrics = $derived(imm.compact ? pane === "lyrics" : imm.shown.right.visible);
  const showNow = $derived(!imm.compact || pane === "now");
  // How far the track is, as the player reports it (0 to 1): what a universe draws from it never moves on its own.
  const progress = $derived(ps.duration > 0 ? Math.min(1, Math.max(0, ps.position / ps.duration)).toFixed(4) : "0");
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
    // Esc leaves, unless a dialog (lyrics picker…) or a menu is open: it closes that first.
    if (e.key === "Escape" && !document.querySelector('[role="dialog"], [role="menu"]')) {
      e.preventDefault();
      closeImmersive();
    }
  }

  // Splitters: pointer drag or ←/→ (16 px). A composition may put a zone on either side: the
  // splitter is on one edge of its zone, and the zone grows away from the other.
  function grip(z: "left" | "right", el: HTMLElement) {
    const r = el.parentElement!.querySelector(z === "left" ? ".u-list" : ".u-lyrics")!.getBoundingClientRect();
    const b = el.getBoundingClientRect();
    return { r, onRight: b.left + b.width / 2 > r.left + r.width / 2 };
  }
  function drag(z: "left" | "right", e: PointerEvent) {
    const el = e.currentTarget as HTMLElement;
    const { r, onRight } = grip(z, el);
    el.setPointerCapture(e.pointerId);
    const move = (ev: PointerEvent) => setWidth(z, onRight ? ev.clientX - r.left : r.right - ev.clientX);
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
    const grow = (e.key === "ArrowRight") === grip(z, e.currentTarget as HTMLElement).onRight;
    setWidth(z, imm.shown[z].width + (grow ? 16 : -16));
  }

  const hasTrack = $derived(ps.current !== null);
</script>

<svelte:window onkeydown={onKey} onpointermove={wake} />

<div class="imm" class:compact={imm.compact} role="region" aria-label="Mode immersif">
  <div class="topbar" class:idle onfocusin={wake} bind:this={topbar}>
    {#if imm.compact}
      <div class="panes" role="tablist" aria-label="Zones">
        <button role="tab" aria-selected={pane === "now"} onclick={() => (pane = "now")}>Lecture</button>
        <button role="tab" aria-selected={pane === "list"} onclick={() => (pane = "list")}>File</button>
        <button role="tab" aria-selected={pane === "lyrics"} onclick={() => (pane = "lyrics")}>Paroles</button>
      </div>
    {:else if imm.tools}
      <div class="group" role="group" aria-label="Zones">
        <IconButton label="Bibliothèque et file" active={imm.shown.left.visible} onclick={() => toggleZone("left")}><PanelLeft size={18} /></IconButton>
        <IconButton label="Paroles" active={imm.shown.right.visible} onclick={() => toggleZone("right")}><PanelRight size={18} /></IconButton>
        <Button variant="ghost" onclick={resetLayout}><RotateCcw size={14} /> Disposition par défaut</Button>
      </div>
    {:else}
      <!-- Hidden by the user (Réglages › Apparence): the other buttons stay at their end of the bar. -->
      <span></span>
    {/if}
    <div class="group">
      <IconButton label={imm.fullscreen ? "Quitter le plein écran" : "Plein écran"} onclick={toggleFullscreen}>
        {#if imm.fullscreen}<Minimize2 size={18} />{:else}<Maximize2 size={18} />{/if}
      </IconButton>
      <IconButton label="Quitter le mode immersif (Échap)" onclick={closeImmersive}><X size={18} /></IconButton>
    </div>
  </div>

  <!-- The composition of the zones is the active universe's (tokens/universes.css): this grid only names them. -->
  <div class="zones u-zones" data-left={showList ? 1 : 0} data-right={showLyrics ? 1 : 0} style:--zl="{showList ? imm.shown.left.width : 0}px" style:--zr="{showLyrics ? imm.shown.right.width : 0}px">
    {#if showList}
      <section class="panel left u-list" aria-label="Bibliothèque et file d'attente" use:frosted>
        <div class="ztabs" role="tablist">
          <button role="tab" aria-selected={tab === "queue"} onclick={() => (tab = "queue")}>File d'attente</button>
          <button role="tab" aria-selected={tab === "library"} onclick={() => (tab = "library")}>Bibliothèque</button>
        </div>
        {#if tab === "queue"}
          <TrackMenu class="queue-menu" find={queueEntry}>
          <ol class="queue">
            {#each queue.items as item, i (i + item.path)}
              <li data-queue-index={i}>
                <button class="row u-row" class:current={i === queue.index} aria-current={i === queue.index ? "true" : undefined} onclick={() => player({ type: "jump", index: i })}>
                  <span class="txt">
                    <span class="t ellipsis">{item.title}</span>
                    <span class="a ellipsis">{item.artist} · {formatTime(item.duration)}</span>
                  </span>
                </button>
              </li>
            {:else}
              <li class="dim">La file est vide.</li>
            {/each}
          </ol>
          </TrackMenu>
        {:else}
          <input type="search" bind:value={query} placeholder="Rechercher" aria-label="Rechercher dans la bibliothèque" />
          <div class="list"><TrackList {tracks} label="Résultats de la bibliothèque" /></div>
        {/if}
      </section>
      <!-- A focusable separator is the WAI-ARIA "window splitter" pattern (keyboard-resizable). -->
      <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
      <div class="split sl" role="separator" aria-orientation="vertical" aria-label="Largeur de la bibliothèque" aria-valuenow={imm.shown.left.width} aria-valuemin={220} aria-valuemax={560} tabindex="0" onpointerdown={(e) => drag("left", e)} onkeydown={(e) => nudge("left", e)}></div>
    {/if}

    {#if showNow}
      <section class="u-center" aria-label="Lecture en cours">
        <div class="u-plate" aria-hidden="true" use:frosted></div>
        <div class="u-stage" use:frosted>
          {#if ps.current}
            <div class="u-cover" style:--p={progress}><Cover path={ps.current.cover} fill alt="" seed={coverSeed(ps.current)} title={ps.current.title} /></div>
            <div class="u-meta">
              <h1 class="u-title" title={ps.current.title}>{ps.current.title}</h1>
              <p class="artist ellipsis">{ps.current.artist}</p>
              {#if ps.current.album}<p class="dim ellipsis">{ps.current.album}</p>{/if}
            </div>
          {:else}
            <p class="u-meta dim">Aucune lecture en cours.</p>
          {/if}
        </div>
        <div class="u-viz"><Visualizer /></div>
        <div class="u-deck" style:--p={progress} use:frosted>
          <i class="u-reel" aria-hidden="true"></i>
          <div class="controls">
            <IconButton label="Précédent" disabled={!hasTrack} onclick={() => player({ type: "prev" })}><SkipBack size={22} /></IconButton>
            <IconButton size="l" label={ps.status === "playing" ? "Pause" : "Lecture"} disabled={!hasTrack} onclick={() => player({ type: "toggle" })}>
              {#if ps.status === "playing"}<Pause size={26} />{:else}<Play size={26} />{/if}
            </IconButton>
            <IconButton label="Suivant" disabled={!hasTrack} onclick={() => player({ type: "next" })}><SkipForward size={22} /></IconButton>
          </div>
          <div class="seekwrap"><SeekBar /></div>
          <i class="u-reel" aria-hidden="true"></i>
        </div>
      </section>
    {/if}

    {#if showLyrics}
      <!-- A focusable separator is the WAI-ARIA "window splitter" pattern (keyboard-resizable). -->
      <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
      <div class="split sr" role="separator" aria-orientation="vertical" aria-label="Largeur des paroles" aria-valuenow={imm.shown.right.width} aria-valuemin={220} aria-valuemax={560} tabindex="0" onpointerdown={(e) => drag("right", e)} onkeydown={(e) => nudge("right", e)}></div>
      <section class="panel right u-lyrics" aria-label="Paroles" use:frosted>
        <h2>Paroles</h2>
        <LyricsView size="l" source={false} />
      </section>
    {/if}
  </div>
</div>

<style>
  .imm { position: fixed; inset: 0; z-index: 40; display: flex; flex-direction: column; gap: var(--space-2); padding: var(--imm-pad); background: color-mix(in srgb, var(--c-bg) var(--imm-veil), transparent); }
  .topbar { display: flex; justify-content: space-between; align-items: center; gap: var(--space-2); padding: var(--space-2) var(--space-2) 0; transition: opacity var(--dur-med) ease-out; }
  .topbar.idle:not(:focus-within) { opacity: 0.15; }
  .group { display: flex; align-items: center; gap: var(--space-1); }
  .zones { flex: 1; }
  .panel { display: flex; flex-direction: column; padding: var(--space-3) 0; }
  /* On the edge of its zone, over the gap; a composition says which edge, or that there is none. */
  .split { align-self: stretch; width: 12px; margin: 0 -6px; z-index: 5; cursor: col-resize; border-radius: var(--radius-s); }
  .split.sl { grid-area: list; justify-self: var(--list-split); display: var(--list-split-display); }
  .split.sr { grid-area: lyrics; justify-self: var(--lyrics-split); display: var(--lyrics-split-display); }
  .split:hover, .split:focus-visible { background: color-mix(in srgb, var(--c-accent) 30%, transparent); }
  .ztabs, .panes { display: flex; flex: none; gap: var(--space-1); }
  .ztabs { padding: 0 var(--space-3) var(--space-2); }
  .ztabs button, .panes button { flex: 1; min-height: 36px; padding: 0 var(--space-3); border: 0; border-radius: var(--radius-s); background: none; color: var(--on-glass-dim); font: inherit; cursor: pointer; }
  .ztabs button[aria-selected="true"], .panes button[aria-selected="true"] { background: var(--surface-2); color: var(--on-glass); font-weight: 600; }
  .panes { flex: 1; max-width: 420px; background: var(--surface-bare); border-radius: var(--radius-m); padding: var(--space-1); }
  .panes button { color: var(--c-text); }
  .panes button[aria-selected="true"] { background: var(--c-accent); color: var(--c-accent-text); }
  .left :global(.queue-menu) { flex: 1; min-height: 0; overflow: auto; }
  /* One row per track by default; a composition may lay them out as a grid or as a shelf. */
  .queue {
    list-style: none;
    margin: 0;
    padding: 0 var(--space-2) var(--space-2);
    counter-reset: q;
    display: grid;
    grid-template-columns: var(--queue-cols);
    grid-template-rows: var(--queue-rows);
    grid-auto-flow: var(--queue-flow);
    grid-auto-columns: var(--queue-auto-cols);
    gap: var(--queue-gap);
    min-height: 100%;
    align-content: start;
  }
  .queue li { counter-increment: q; min-width: 0; }
  .row {
    width: 100%;
    height: 100%;
    display: flex;
    align-items: baseline;
    gap: var(--space-3);
    text-align: left;
    padding: var(--row-pad);
    border: solid var(--c-border);
    border-width: var(--row-border);
    border-radius: var(--row-radius);
    background: var(--row-bg);
    color: var(--row-ink, inherit);
    font: inherit;
    cursor: pointer;
    transition: background-color var(--dur-fast) ease-out;
  }
  .row::before { content: var(--row-prefix); flex: none; color: var(--row-ink-dim, var(--on-glass-dim)); font-size: calc(var(--font-size-base) * 12 / 14); font-variant-numeric: tabular-nums; }
  .row.current::before { content: var(--row-prefix-current); color: var(--row-current-ink, var(--on-glass-accent)); }
  .row:hover { background: var(--row-hover-bg); }
  .row.current { background: var(--row-current-bg); box-shadow: var(--row-current-shadow); }
  .row.current .t { color: var(--row-current-ink, var(--on-glass-accent)); font-weight: 600; }
  .row.current .a { color: var(--row-current-ink-dim, var(--row-ink-dim, var(--on-glass-dim))); }
  .txt { flex: 1; min-width: 0; display: flex; flex-direction: column; }
  .a { color: var(--row-ink-dim, var(--on-glass-dim)); font-size: calc(var(--font-size-base) * 12 / 14); }
  .left input { margin: 0 var(--space-3) var(--space-2); }
  .list { flex: 1; min-height: 0; padding: 0 var(--space-2); }
  .right h2 { display: var(--lyrics-head); font-size: calc(var(--font-size-base) * 16 / 14); padding: 0 var(--space-4) var(--space-2); margin: 0; }
  .u-meta p { margin: 0; }
  .u-title { margin: 0 0 var(--space-1); }
  .artist { font-size: calc(var(--font-size-base) * 18 / 14); }
  .controls { display: flex; flex: none; align-items: center; gap: var(--space-3); }
  .seekwrap { flex: 1; min-width: 0; width: 100%; max-width: var(--seek-max); }

  /* A narrow window: one zone at a time, chosen with the tabs of the top bar. Nothing is cut and
     nothing overlaps: the composition's own grid is left for a single column. */
  .compact .zones { display: flex; flex-direction: column; }
  .compact .zones > :global(*), .compact :global(.u-center > *) { margin: calc(var(--imm-gap) / 2) !important; }
  .compact .panel, .compact :global(.u-stage) { flex: 1; }
  .compact :global(.u-stage) { flex-direction: column; align-items: center; justify-content: center; text-align: center; padding: var(--space-4); --cover-size: min(72cqw, 100cqh - 12em); --title-size: calc(var(--font-size-base) * 22 / 14); --title-lines: 2; }
  .compact :global(.u-meta) { writing-mode: horizontal-tb; height: auto; align-self: auto; }
  .compact :global(.u-plate), .compact .split { display: none; }
  .compact :global(.u-viz) { width: auto; height: 56px; flex: none; }
  .compact :global(.u-deck) { flex: none; flex-direction: column; max-width: none; padding: var(--space-3) var(--space-4); gap: var(--space-1); border-radius: var(--radius-l); }
  .compact :global(.u-reel) { display: none; }
  .compact .queue { grid-template-columns: minmax(0, 1fr); grid-template-rows: none; grid-auto-flow: row; }
</style>
