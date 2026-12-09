<script lang="ts">
  import { Play, Pause, SkipBack, SkipForward, Shuffle, Repeat, Repeat1, Volume2, Volume1, VolumeX, X, Minimize2, Maximize2, Settings, MicVocal, ListMusic, Library, ListVideo, UsersRound, Disc3, Heart, AudioLines, Image as ImageIcon } from "@lucide/svelte";
  import IconButton from "./ui/IconButton.svelte";
  import Slider from "./ui/Slider.svelte";
  import SeekBar from "./SeekBar.svelte";
  import Visualizer from "./Visualizer.svelte";
  import LyricsView from "./LyricsView.svelte";
  import TrackMenu, { type MenuEntry } from "./TrackMenu.svelte";
  import HoloBrowse, { type BrowseKind } from "./HoloBrowse.svelte";
  import HoloGallery, { type GalleryCard } from "./HoloGallery.svelte";
  import HoloPanels from "./HoloPanels.svelte";
  import { player } from "./api";
  import { ps, queue } from "./player.svelte";
  import { lib, libState, playFrom, recentTracks, type Album, type Track } from "./library.svelte";
  import { formatTime } from "./format";
  import { go, openSettings } from "./nav.svelte";
  import { imm, closeImmersive, toggleFullscreen, setHoloCover } from "./immersive.svelte";
  import Cover from "./Cover.svelte";
  import { coverSeed } from "./genCover";
  import { fxNow } from "./appearance.svelte";
  import { interleave } from "./holo";
  import { watchAnalysis } from "./viz/analysis";
  import { viz } from "./viz/store.svelte";

  // The immersive mode of the Futuriste theme: one tilted frame afloat in space. A composition of
  // its own, not a player of its own: every control sends the same messages as the player bar, and
  // what is shown (position, state, measures of the sound) is what Rust reports.
  type Pane = "now" | BrowseKind;
  let pane = $state<Pane>("now");
  // Closed each time the mode opens: the lyrics are asked for, never imposed on the scene.
  let lyricsOpen = $state(false);
  let frame: HTMLElement | undefined = $state();

  const NAV: { id: Pane; label: string; icon: typeof Play }[] = [
    { id: "now", label: "Lecture", icon: AudioLines },
    { id: "library", label: "Bibliothèque", icon: Library },
    { id: "playlists", label: "Playlists", icon: ListVideo },
    { id: "artists", label: "Artistes", icon: UsersRound },
    { id: "albums", label: "Albums", icon: Disc3 },
    { id: "favorites", label: "Favoris", icon: Heart },
    { id: "queue", label: "File d'attente", icon: ListMusic },
  ];

  const hasTrack = $derived(ps.current !== null);
  const nextRepeat = { off: "all", all: "one", one: "off" } as const;
  const repeatLabel = { off: "Répétition désactivée", all: "Répéter la file", one: "Répéter le morceau" } as const;
  const stateLabel = { playing: "En lecture", paused: "En pause", stopped: "À l'arrêt" } as const;

  // Focus moves into the scene (the app behind it is inert while it is open).
  $effect(() => {
    frame?.querySelector<HTMLElement>(".bigplay")?.focus();
  });

  function onKey(e: KeyboardEvent) {
    // Esc leaves, unless a dialog (lyrics picker…) or a menu is open: it closes that first.
    if (e.key === "Escape" && !document.querySelector('[role="dialog"], [role="menu"]')) {
      e.preventDefault();
      closeImmersive();
    }
  }

  async function toSettings() {
    await closeImmersive();
    go("settings");
  }
  async function toAudio() {
    await closeImmersive();
    openSettings("audio");
  }

  // ---- the galleries: albums and what was played last on the left, artists and what was added
  // last on the right. All of it is read from the library; a card never stands for nothing.
  const POOL = 60;
  let albums = $state<Album[]>([]);
  let added = $state<Track[]>([]);
  let leftCards = $state<GalleryCard[]>([]);
  let rightCards = $state<GalleryCard[]>([]);
  const trackCard = (t: Track): GalleryCard => ({ kind: "track", title: t.title, sub: t.artist, cover: t.cover, track: t });
  $effect(() => {
    void libState.version;
    Promise.all([lib.albums(), lib.groups("artist"), recentTracks(POOL), lib.tracks()])
      .then(([al, artists, recent, all]) => {
        albums = al;
        added = all.filter((t) => !t.missing).sort((a, b) => b.addedAt - a.addedAt).slice(0, POOL);
        const albumCards = al.slice(0, POOL).map((a): GalleryCard => ({ kind: "album", title: a.album, sub: a.artist, cover: a.cover }));
        const artistCards = artists.slice(0, POOL).map((g): GalleryCard => ({ kind: "artist", title: g.name, sub: `${g.tracks} titre${g.tracks > 1 ? "s" : ""}`, cover: g.cover }));
        leftCards = interleave(albumCards, recent.filter((t) => !t.missing).map(trackCard));
        rightCards = interleave(artistCards, added.map(trackCard));
      })
      .catch(() => {
        /* no gallery without a library: the frame works alone */
      });
  });

  /** What a card of the gallery asked to open in the frame. */
  let picked = $state<{ label: string; sub?: string } | null>(null);
  function pickCard(c: GalleryCard, pool: GalleryCard[]) {
    if (c.kind === "track") {
      // The track plays at once; the others of its gallery follow it in the queue.
      if (c.track) playFrom(pool.flatMap((x) => (x.track ? [x.track] : [])), c.track);
      return;
    }
    picked = c.kind === "album" ? { label: c.title, sub: c.sub } : { label: c.title };
    pane = c.kind === "album" ? "albums" : "artists";
  }
  function openAlbum(a: Album) {
    picked = { label: a.album, sub: a.artist };
    pane = "albums";
  }

  // Cards behind the frame cannot be reached: the galleries are told how wide it is.
  let inner = $state(320);
  $effect(() => {
    if (!frame) return;
    const el = frame;
    const ro = new ResizeObserver(() => (inner = el.offsetWidth / 2));
    ro.observe(el);
    return () => ro.disconnect();
  });

  // The scene moves by itself only where animations are allowed; where Windows asks for reduced
  // motion, only once the user chose « Animer quand même » (the visualizer's own setting).
  const reduced = matchMedia("(prefers-reduced-motion: reduce)").matches;
  const fx = $derived(fxNow());
  const drift = $derived(fx.animate && (!reduced || viz.settings.force));

  // The light under the frame follows the level Rust measures; without a measure it rests.
  let pulse: HTMLElement | undefined = $state();
  $effect(() => {
    if (!pulse) return;
    const el = pulse;
    let shown = 0;
    return watchAnalysis((f) => {
      shown += ((f ? f.bass * 0.6 + f.level * 0.4 : 0) - shown) * 0.35;
      el.style.opacity = (0.45 + 0.55 * shown).toFixed(3);
    });
  });

  /** What plays, for the right-click menu on its title. */
  function nowEntry(): MenuEntry | null {
    const index = queue.index;
    return ps.current && index !== null ? { item: ps.current, play: () => player({ type: "jump", index }), queueIndex: index } : null;
  }
</script>

<svelte:window onkeydown={onKey} />

<div class="holo" role="region" aria-label="Mode immersif">
  <div class="space" class:still={!drift} aria-hidden="true">
    <i class="stars"></i><i class="stars far"></i><i class="galaxy"></i><i class="arc"></i><i class="arc far"></i>
    {#each Array(14) as _, i (i)}<i class="dust" style:--i={i}></i>{/each}
    <i class="floor"><i class="grid"></i></i><i class="pulse" bind:this={pulse}></i>
  </div>

  <HoloGallery side="left" cards={leftCards} playingId={ps.current?.trackId ?? null} {drift} fps={fx.fps} {inner} onpick={(c) => pickCard(c, leftCards)} />
  <HoloGallery side="right" cards={rightCards} playingId={ps.current?.trackId ?? null} {drift} fps={fx.fps} {inner} onpick={(c) => pickCard(c, rightCards)} />
  <HoloPanels {added} {albums} onopen={openAlbum} onaudio={toAudio} />

  <div class="rig">
    <section class="frame" aria-label="Lecteur" bind:this={frame}>
      <header class="top">
        <AudioLines size={24} class="logo" aria-hidden="true" />
        <span class="brand">Myvibes</span>
        <TrackMenu class="holo-now" find={nowEntry}>
          {#if ps.current}
            <h1 class="ellipsis" title={ps.current.title}>{ps.current.title}</h1>
            <p class="dim ellipsis">{ps.current.artist}{ps.current.album ? ` · ${ps.current.album}` : ""}</p>
          {:else}
            <p class="dim">Aucune lecture en cours.</p>
          {/if}
        </TrackMenu>
        <IconButton label="Réglages (quitte le mode immersif)" onclick={toSettings}><Settings size={18} /></IconButton>
        <IconButton label={imm.fullscreen ? "Quitter le plein écran" : "Plein écran"} onclick={toggleFullscreen}>
          {#if imm.fullscreen}<Minimize2 size={18} />{:else}<Maximize2 size={18} />{/if}
        </IconButton>
        <IconButton label="Revenir à l'interface classique (Échap)" onclick={closeImmersive}><X size={18} /></IconButton>
      </header>

      <div class="mid">
        <nav aria-label="Parcourir">
          {#each NAV as n (n.id)}
            <button class="item" class:current={pane === n.id} aria-current={pane === n.id ? "page" : undefined} onclick={() => { picked = null; pane = n.id; }}>
              <n.icon size={16} />
              <span class="ellipsis">{n.label}</span>
            </button>
          {/each}
        </nav>

        {#if pane === "now"}
          <div class="stage">
            {#if imm.cover && ps.current}
              <div class="art"><Cover path={ps.current.cover} fill alt="" seed={coverSeed(ps.current)} title={ps.current.title} /></div>
            {:else}
              <div class="vizbox"><Visualizer /></div>
            {/if}
            <div class="swap">
              <IconButton label={imm.cover ? "Afficher le visualiseur" : "Afficher la pochette"} onclick={() => setHoloCover(!imm.cover)}>
                {#if imm.cover}<AudioLines size={18} />{:else}<ImageIcon size={18} />{/if}
              </IconButton>
            </div>
            <button class="bigplay" class:over={imm.cover && hasTrack} aria-label={ps.status === "playing" ? "Pause" : "Lecture"} disabled={!hasTrack} onclick={() => player({ type: "toggle" })}>
              {#if ps.status === "playing"}<Pause size={40} />{:else}<Play size={40} />{/if}
            </button>
            <p class="progress">{formatTime(ps.position)} / {formatTime(ps.duration)} · {stateLabel[ps.status]}</p>
          </div>
        {:else}
          <HoloBrowse kind={pane} pick={picked} />
        {/if}

        <aside class="drawer" class:open={lyricsOpen} aria-label="Paroles" inert={!lyricsOpen}>
          {#if lyricsOpen}
            <div class="sheet">
              <h2>Paroles</h2>
              <LyricsView size="m" source={false} />
            </div>
          {/if}
        </aside>
      </div>

      <footer class="deck">
        <div class="seek"><SeekBar /></div>
        <div class="controls">
          <IconButton label={ps.shuffle ? "Désactiver la lecture aléatoire" : "Lecture aléatoire"} active={ps.shuffle} onclick={() => player({ type: "shuffle", on: !ps.shuffle })}><Shuffle size={16} /></IconButton>
          <IconButton label="Précédent" disabled={!hasTrack} onclick={() => player({ type: "prev" })}><SkipBack size={18} /></IconButton>
          <IconButton size="l" label={ps.status === "playing" ? "Pause" : "Lecture"} disabled={!hasTrack} onclick={() => player({ type: "toggle" })}>
            {#if ps.status === "playing"}<Pause size={22} />{:else}<Play size={22} />{/if}
          </IconButton>
          <IconButton label="Suivant" disabled={!hasTrack} onclick={() => player({ type: "next" })}><SkipForward size={18} /></IconButton>
          <IconButton label={repeatLabel[ps.repeat]} active={ps.repeat !== "off"} onclick={() => player({ type: "repeat", mode: nextRepeat[ps.repeat] })}>
            {#if ps.repeat === "one"}<Repeat1 size={16} />{:else}<Repeat size={16} />{/if}
          </IconButton>
          <div class="volume">
            <IconButton label={ps.muted ? "Réactiver le son" : "Couper le son"} onclick={() => player({ type: "mute", muted: !ps.muted })}>
              {#if ps.muted || ps.volume === 0}<VolumeX size={18} />{:else if ps.volume < 0.5}<Volume1 size={18} />{:else}<Volume2 size={18} />{/if}
            </IconButton>
            <Slider label="Volume" value={ps.volume} valueText="{Math.round(ps.volume * 100)} %" oninput={(v) => { ps.volume = v; player({ type: "volume", value: v }); }} />
          </div>
          <button class="chip" aria-pressed={lyricsOpen} onclick={() => (lyricsOpen = !lyricsOpen)}><MicVocal size={16} /> Paroles</button>
          <button class="chip" aria-pressed={pane === "queue"} onclick={() => (pane = pane === "queue" ? "now" : "queue")}><ListMusic size={16} /> File d'attente</button>
        </div>
      </footer>
    </section>
  </div>
</div>

<style>
  /* Colours, radius, tilt and glow are the universe's (`--holo-*`, tokens/universes.css › orbital). */
  .holo {
    position: fixed;
    inset: 0;
    z-index: 40;
    overflow: hidden;
    display: grid;
    place-items: center;
    padding: var(--space-4);
    color: var(--c-text);
    background: var(--holo-space);
  }

  /* The scene: two depths of stars, a galaxy, arcs of light, dust adrift, and a dark floor whose
     grid runs to the horizon and mirrors the frame. Nothing here carries information. */
  .space, .space i { position: absolute; pointer-events: none; }
  .space { inset: 0; }
  .stars { inset: 0; background-image: var(--holo-stars), var(--holo-stars-near); background-size: auto, var(--holo-star-tile) var(--holo-star-tile); }
  .stars.far { background-image: var(--holo-stars-far); background-size: calc(var(--holo-star-tile) * 0.62) calc(var(--holo-star-tile) * 0.62); opacity: 0.7; animation: twinkle 7s ease-in-out infinite alternate; }
  .galaxy { left: 52%; top: 3%; width: 38%; height: 24%; background: var(--holo-galaxy); transform: rotate(-22deg); }
  .arc { left: 3%; right: 3%; top: 12%; height: 80%; border-radius: 50%; border-top: 1px solid var(--holo-line); }
  .arc.far { left: -4%; right: -4%; top: 20%; border-top-style: dashed; opacity: 0.6; }
  .dust {
    left: calc(6% + var(--i) * 6.4%);
    top: calc(18% + mod(var(--i) * 37, 52) * 1%);
    width: calc(var(--u) * (2 + mod(var(--i), 3)));
    aspect-ratio: 1;
    border-radius: 50%;
    background: var(--holo-a);
    opacity: 0.75;
    animation: adrift calc(22s + var(--i) * 3s) ease-in-out calc(var(--i) * -5s) infinite alternate;
  }
  .dust:nth-child(odd) { background: var(--holo-b); }
  .dust:nth-child(3n) { background: var(--c-text); }
  .floor { left: 0; right: 0; bottom: 0; height: 21%; overflow: hidden; background: var(--holo-floor); border-top: 1px solid var(--holo-line); perspective: calc(var(--u) * 420); perspective-origin: 50% 0; }
  .grid { left: -60%; right: -60%; top: 0; height: 320%; transform-origin: 50% 0; transform: rotateX(76deg); background: var(--holo-grid); background-size: var(--holo-grid-step) var(--holo-grid-step); mask-image: linear-gradient(transparent, #000 12%, transparent 85%); }
  .pulse { left: 14%; right: 14%; bottom: 4%; height: 26%; background: var(--holo-pulse); opacity: 0.45; }
  .still .dust, .still .stars.far { animation: none; }
  @keyframes twinkle { from { opacity: 0.4; } to { opacity: 0.85; } }
  @keyframes adrift { from { transform: translate3d(0, 0, 0); } to { transform: translate3d(calc(var(--u) * 46), calc(var(--u) * -34), 0); } }

  .rig { position: relative; z-index: 2; perspective: var(--holo-depth); max-width: 100%; max-height: 100%; }
  .frame {
    /* The floor mirrors the frame: it floats above it. */
    -webkit-box-reflect: below var(--space-4) linear-gradient(transparent 58%, rgb(0 0 0 / 0.3));
    width: clamp(640px, 48vw, 960px);
    max-width: calc(100vw - var(--space-5) * 2);
    height: clamp(420px, 66vh, 680px);
    max-height: calc(100vh - var(--space-5) * 2);
    display: flex;
    flex-direction: column;
    overflow: hidden;
    border: var(--holo-edge) solid transparent;
    border-radius: var(--holo-radius);
    background: linear-gradient(var(--holo-glass), var(--holo-glass)) padding-box, linear-gradient(125deg, var(--holo-a), var(--holo-m) 45%, var(--holo-b)) border-box;
    box-shadow: var(--holo-glow);
    transform: var(--holo-tilt);
  }

  :global(html.perf-eco) .frame { -webkit-box-reflect: none; }

  .top { flex: none; display: flex; align-items: center; gap: var(--space-2); padding: var(--space-3) var(--space-3) var(--space-3) var(--space-5); border-bottom: 1px solid var(--holo-line); }
  .top :global(.logo) { flex: none; color: var(--holo-a); }
  .brand { font-weight: 600; letter-spacing: 0.04em; margin-right: var(--space-3); }
  .top :global(.holo-now) { flex: 1; min-width: 0; padding-left: var(--space-4); border-left: 1px solid var(--holo-line); }
  h1 { margin: 0; font-family: var(--font-display); font-size: calc(var(--font-size-base) * 19 / 14); font-weight: 600; line-height: 1.2; }
  .top p { margin: 0; font-size: calc(var(--font-size-base) * 12 / 14); }

  .mid { flex: 1; min-height: 0; display: flex; }
  nav { flex: none; width: calc(var(--font-size-base) * 11.5); display: flex; flex-direction: column; gap: 2px; padding: var(--space-2); border-right: 1px solid var(--holo-line); overflow: hidden auto; }
  .item {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    min-height: 36px;
    padding: 0 var(--space-3);
    border: 0;
    border-radius: var(--radius-m);
    background: transparent;
    color: var(--c-text-dim);
    font: inherit;
    text-align: left;
    cursor: pointer;
    transition: background-color var(--dur-fast) ease-out, color var(--dur-fast) ease-out;
  }
  .item :global(svg) { flex: none; }
  .item:hover { background: var(--surface-2); color: var(--c-text); }
  .item.current { background: color-mix(in srgb, var(--holo-a) 16%, transparent); color: var(--c-text); font-weight: 600; }
  .item.current :global(svg) { color: var(--holo-a); }

  /* The measures of the sound around the one large control; the visualizer draws only what Rust sends. */
  .stage { position: relative; flex: 1; min-width: 0; display: grid; place-items: center; container-type: size; }
  .vizbox { position: absolute; inset: var(--space-3) var(--space-3) calc(var(--space-5) + 1em); }
  .vizbox :global(.idle) { align-self: end; }
  .bigplay {
    position: relative;
    z-index: 1;
    width: clamp(84px, 30cqh, 132px);
    aspect-ratio: 1;
    display: grid;
    place-items: center;
    border: var(--holo-edge) solid var(--holo-a);
    border-radius: 50%;
    background: color-mix(in srgb, var(--c-bg) 80%, var(--holo-a));
    color: var(--c-text);
    box-shadow: var(--holo-halo);
    cursor: pointer;
    transition: transform var(--dur-fast) ease-out;
  }
  .bigplay:hover:not(:disabled) { transform: scale(1.05); }
  /* The cover of what plays, in place of the visualizer (the user's choice); the control stays over its centre. */
  .art { position: absolute; width: min(66cqh, 72cqw); aspect-ratio: 1; overflow: hidden; border: 1px solid var(--holo-line); border-radius: var(--holo-card-radius); box-shadow: var(--holo-card-shadow); }
  .bigplay.over { width: clamp(64px, 20cqh, 92px); background: color-mix(in srgb, var(--c-bg) 72%, transparent); }
  .swap { position: absolute; top: var(--space-2); right: var(--space-2); z-index: 2; }
  .bigplay:disabled { opacity: 0.4; cursor: default; }
  .progress { position: absolute; bottom: var(--space-2); margin: 0; font-size: calc(var(--font-size-base) * 12 / 14); color: var(--c-text-dim); font-variant-numeric: tabular-nums; letter-spacing: 0.06em; text-transform: uppercase; }

  /* The lyrics slide in from the right edge of the frame; the stage gives them the room. */
  .drawer { flex: none; width: 0; overflow: hidden; border-left: 0 solid var(--holo-line); background: color-mix(in srgb, var(--c-bg) 55%, transparent); transition: width var(--dur-med) cubic-bezier(0.2, 0.7, 0.2, 1); }
  .drawer.open { width: min(42%, calc(var(--font-size-base) * 24)); border-left-width: 1px; }
  .sheet { height: 100%; display: flex; flex-direction: column; padding: var(--space-3) 0; }
  h2 { margin: 0; padding: 0 var(--space-4) var(--space-2); font-size: calc(var(--font-size-base) * 12 / 14); font-weight: 600; letter-spacing: 0.08em; text-transform: uppercase; color: var(--c-text-dim); }

  .deck { flex: none; display: flex; flex-direction: column; gap: var(--space-1); padding: var(--space-3) var(--space-5) var(--space-3); border-top: 1px solid var(--holo-line); --slider-fill: linear-gradient(90deg, var(--holo-a), var(--holo-b)); }
  .seek { display: flex; align-items: center; gap: var(--space-3); }
  .controls { display: flex; align-items: center; flex-wrap: wrap; gap: var(--space-1) var(--space-2); }
  .volume { flex: 1; min-width: calc(var(--font-size-base) * 9); display: flex; align-items: center; justify-content: center; gap: var(--space-1); }
  .volume :global(.slider) { max-width: calc(var(--font-size-base) * 8); }
  .chip {
    display: inline-flex;
    align-items: center;
    gap: var(--space-2);
    min-height: var(--hit);
    padding: 0 var(--space-3);
    border: 1px solid var(--holo-line);
    border-radius: var(--radius-pill);
    background: transparent;
    color: var(--c-text);
    font: inherit;
    cursor: pointer;
    transition: background-color var(--dur-fast) ease-out, border-color var(--dur-fast) ease-out;
  }
  .chip:hover { background: var(--surface-2); }
  .chip[aria-pressed="true"] { border-color: var(--holo-a); background: color-mix(in srgb, var(--holo-a) 16%, transparent); }
</style>
