<script lang="ts">
  import { open } from "@tauri-apps/plugin-dialog";
  import { FolderOpen, Pencil, Check, Undo2, Redo2, Eye, EyeOff, Shuffle, Download, Library, Play, Pause, SkipBack, SkipForward, Heart, Save, Trash2 } from "@lucide/svelte";
  import Button from "../ui/Button.svelte";
  import IconButton from "../ui/IconButton.svelte";
  import Select from "../ui/Select.svelte";
  import Modal from "../ui/Modal.svelte";
  import Cover from "../Cover.svelte";
  import { coverSeed } from "../genCover";
  import Visualizer from "../Visualizer.svelte";
  import TrackMenu, { type GroupEntry, type MenuEntry } from "../TrackMenu.svelte";
  import { player, type QueueItem } from "../api";
  import { ps, playItems } from "../player.svelte";
  import { lib, libState, playFrom, recentTracks, toItem, type Mix, type Stats, type Track } from "../library.svelte";
  import { go } from "../nav.svelte";
  import { formatDuration, formatTime } from "../format";
  import { layoutState, allLayouts, selectLayout, change, undo, redo, resolve, saveLayout, deleteLayout, WIDGETS, COLS, type Placement, type WidgetId } from "../layout.svelte";

  const AUDIO = ["mp3", "flac", "wav", "m4a", "aac", "ogg", "opus", "webm", "aiff", "aif"];
  const ROW = 84;

  let recent = $state<Track[]>([]);
  let added = $state<Track[]>([]);
  let favs = $state<Track[]>([]);
  let stats = $state<Stats | null>(null);
  let mixes = $state<Mix[]>([]);
  let grid = $state<HTMLDivElement>();
  let saveOpen = $state(false);
  let saveName = $state("");

  $effect(() => {
    void libState.version;
    recentTracks(14).then((t) => (recent = t));
    lib.tracks().then((t) => (added = [...t].sort((a, b) => b.addedAt - a.addedAt).slice(0, 14)));
    lib.tracks({ favorites: true }).then((t) => (favs = t));
    lib.stats("week").then((s) => (stats = s));
    lib.mixes().then((m) => (mixes = m));
  });

  /** The card under the pointer in a shelf, for the right-click menu. */
  function shelfEntry(list: Track[], target: HTMLElement): MenuEntry | null {
    const id = Number(target.closest<HTMLElement>("[data-shelf-track]")?.dataset.shelfTrack);
    const track = list.find((t) => t.id === id);
    return track ? { item: toItem(track), track, play: () => playFrom(list, track) } : null;
  }

  /** The mix card under the pointer, for the right-click menu. */
  function mixEntry(target: HTMLElement): GroupEntry | null {
    const m = mixes[Number(target.closest<HTMLElement>("[data-mix]")?.dataset.mix)];
    return m ? { load: () => Promise.resolve(m.tracks) } : null;
  }

  /** Four albums of the mix, or its first cover while it spans fewer. */
  function mosaic(m: Mix): (string | null)[] {
    const covers = [...new Set(m.tracks.map((t) => t.cover).filter((c): c is string => !!c))];
    return covers.length >= 4 ? covers.slice(0, 4) : [covers[0] ?? null];
  }

  const heardWith = (m: Mix) => (m.artists.length > 1 ? `avec ${m.artists[0]}, ${m.artists[1]} et d'autres` : m.artists[0] ? `avec ${m.artists[0]}` : "");

  async function openFiles() {
    const picked = await open({ multiple: true, filters: [{ name: "Audio", extensions: AUDIO }] });
    if (!picked) return;
    const paths = Array.isArray(picked) ? picked : [picked];
    const items: QueueItem[] = paths.map((p) => ({ trackId: null, path: p, title: p.split(/[\\/]/).pop()!.replace(/\.[^.]+$/, ""), artist: "", album: "", duration: 0, cover: null }));
    playItems(items);
  }

  async function shuffleAll() {
    const t = (await lib.tracks()).filter((x) => !x.missing);
    if (!t.length) return;
    player({ type: "shuffle", on: true });
    playItems(t.map(toItem), Math.floor(Math.random() * t.length));
  }

  // ------------------------------------------------------------ edit mode: pointer + keyboard
  function update(id: WidgetId, patch: Partial<Placement>) {
    const next = layoutState.current.map((p) => (p.id === id ? { ...p, ...patch } : p));
    change(resolve(next, id));
  }

  function drag(e: PointerEvent, p: Placement, kind: "move" | "resize") {
    if (!layoutState.editing || !grid) return;
    e.preventDefault();
    const cell = grid.clientWidth / COLS;
    const start = { x: e.clientX, y: e.clientY, p: { ...p } };
    const target = e.currentTarget as HTMLElement;
    target.setPointerCapture(e.pointerId);
    let last = "";
    const move = (ev: PointerEvent) => {
      const dx = Math.round((ev.clientX - start.x) / cell);
      const dy = Math.round((ev.clientY - start.y) / ROW);
      const patch = kind === "move" ? { x: start.p.x + dx, y: start.p.y + dy } : { w: start.p.w + dx, h: start.p.h + dy };
      const key = JSON.stringify(patch);
      if (key === last) return;
      last = key;
      // Live feedback without flooding the undo stack: replace, then record once on release.
      layoutState.current = resolve(layoutState.current.map((q) => (q.id === p.id ? { ...q, ...patch } : q)), p.id);
    };
    const before = structuredClone($state.snapshot(layoutState.current)) as Placement[];
    const up = () => {
      target.removeEventListener("pointermove", move);
      target.removeEventListener("pointerup", up);
      const after = layoutState.current;
      layoutState.current = before;
      change(after);
    };
    target.addEventListener("pointermove", move);
    target.addEventListener("pointerup", up);
  }

  function onKey(e: KeyboardEvent, p: Placement) {
    if (!layoutState.editing) return;
    const d = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] }[e.key];
    if (d) {
      e.preventDefault();
      update(p.id, e.shiftKey ? { w: p.w + d[0], h: p.h + d[1] } : { x: p.x + d[0], y: p.y + d[1] });
    } else if (e.key.toLowerCase() === "h") {
      update(p.id, { visible: false });
    }
  }

  const visible = $derived(layoutState.current.filter((p) => p.visible));
  const hiddenWidgets = $derived(layoutState.current.filter((p) => !p.visible));
  const isCustom = $derived(!allLayouts().find((l) => l.name === layoutState.activeName)?.builtin);
</script>

<section class="home">
  <header>
    <h1>Accueil</h1>
    <Select label="Disposition" value={layoutState.activeName} options={allLayouts().map((l) => ({ value: l.name, label: l.name }))} onchange={selectLayout} />
    {#if layoutState.editing}
      <IconButton label="Annuler" disabled={!layoutState.undo.length} onclick={undo}><Undo2 size={16} /></IconButton>
      <IconButton label="Rétablir" disabled={!layoutState.redo.length} onclick={redo}><Redo2 size={16} /></IconButton>
      <Button onclick={() => { saveName = isCustom ? layoutState.activeName : ""; saveOpen = true; }}><Save size={14} /> Enregistrer</Button>
      {#if isCustom}<IconButton label="Supprimer cette disposition" onclick={() => deleteLayout(layoutState.activeName)}><Trash2 size={16} /></IconButton>{/if}
      <Button variant="primary" onclick={() => (layoutState.editing = false)}><Check size={14} /> Terminer</Button>
    {:else}
      <Button variant="ghost" onclick={() => (layoutState.editing = true)}><Pencil size={14} /> Modifier la disposition</Button>
    {/if}
  </header>

  {#if layoutState.editing}
    <p class="hint dim">Glissez l'en-tête pour déplacer, le coin pour redimensionner. Au clavier : flèches = déplacer, Maj+flèches = redimensionner, H = masquer.</p>
    {#if hiddenWidgets.length}
      <div class="hidden-list">
        <span class="dim">Masqués :</span>
        {#each hiddenWidgets as p (p.id)}
          <Button variant="ghost" onclick={() => update(p.id, { visible: true, y: 0 })}><Eye size={14} /> {WIDGETS[p.id].label}</Button>
        {/each}
      </div>
    {/if}
  {/if}

  <div class="grid" class:editing={layoutState.editing} bind:this={grid} style:--row="{ROW}px">
    {#each visible as p (p.id)}
      <!-- Focusable only in edit mode, where arrows move it and Shift+arrows resize it. -->
      <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
      <article
        class="widget"
        style:grid-column="{p.x + 1} / span {p.w}"
        style:grid-row="{p.y + 1} / span {p.h}"
        aria-label={WIDGETS[p.id].label}
        tabindex={layoutState.editing ? 0 : undefined}
        onkeydown={(e) => onKey(e, p)}
      >
        {#if layoutState.editing}
          <div class="whead" onpointerdown={(e) => drag(e, p, "move")} role="presentation">
            <span>{WIDGETS[p.id].label}</span>
            <IconButton size="s" label="Masquer {WIDGETS[p.id].label}" onclick={() => update(p.id, { visible: false })}><EyeOff size={13} /></IconButton>
          </div>
          <div class="resize" onpointerdown={(e) => drag(e, p, "resize")} role="presentation" title="Redimensionner"></div>
        {/if}
        <div class="wbody">
          {#if p.id === "nowPlaying"}
            <div class="np">
              <Cover path={ps.current?.cover} size={Math.min(140, p.h * ROW - 60)} seed={ps.current ? coverSeed(ps.current) : undefined} title={ps.current?.title} />
              <div class="npm">
                <span class="t ellipsis">{ps.current?.title ?? "Rien en lecture"}</span>
                <span class="dim ellipsis">{ps.current?.artist ?? ""}</span>
                <span class="dim small">{formatTime(ps.position)} / {formatTime(ps.duration)}</span>
                <div class="ctrl">
                  <IconButton label="Précédent" onclick={() => player({ type: "prev" })}><SkipBack size={16} /></IconButton>
                  <IconButton label={ps.status === "playing" ? "Pause" : "Lecture"} onclick={() => player({ type: "toggle" })}>
                    {#if ps.status === "playing"}<Pause size={18} />{:else}<Play size={18} />{/if}
                  </IconButton>
                  <IconButton label="Suivant" onclick={() => player({ type: "next" })}><SkipForward size={16} /></IconButton>
                </div>
              </div>
            </div>
          {:else if p.id === "recent" || p.id === "added"}
            {@const list = p.id === "recent" ? recent : added}
            <h2>{WIDGETS[p.id].label}</h2>
            {#if list.length === 0}<p class="dim small">Rien pour l'instant.</p>{/if}
            <TrackMenu class="shelf-menu" find={(el) => shelfEntry(list, el)}>
            <ul class="shelf">
              {#each list as t (t.id)}
                <li data-shelf-track={t.id}>
                  <button class="card" onclick={() => playFrom(list, t)} title="{t.title} — {t.artist}">
                    <Cover path={t.cover} size={Math.max(64, Math.min(132, p.h * ROW - 120))} seed={coverSeed(t)} title={t.title} />
                    <span class="ct ellipsis">{t.title}</span>
                    <span class="cs ellipsis dim">{t.artist}</span>
                  </button>
                </li>
              {/each}
            </ul>
            </TrackMenu>
          {:else if p.id === "mixes"}
            {@const side = Math.max(64, Math.min(132, p.h * ROW - 120))}
            <h2>{WIDGETS[p.id].label}</h2>
            {#if mixes.length === 0}<p class="dim small">Pas encore de mix : il faut au moins 30 titres, avec des genres assez fournis.</p>{/if}
            <TrackMenu class="shelf-menu" find={mixEntry}>
            <ul class="shelf">
              {#each mixes as m, i (m.key)}
                {@const covers = mosaic(m)}
                <li data-mix={i}>
                  <button class="card" onclick={() => playItems(m.tracks.map(toItem))} title="{m.label} : {m.tracks.length} titres">
                    <span class="mosaic" style:width="{side}px" aria-hidden="true">
                      {#each covers as c, j (j)}<Cover path={c} size={covers.length > 1 ? side / 2 : side} seed={m.key} title={m.label} />{/each}
                    </span>
                    <span class="ct ellipsis">{m.label}</span>
                    <span class="cs ellipsis dim">{heardWith(m)}</span>
                  </button>
                </li>
              {/each}
            </ul>
            </TrackMenu>
          {:else if p.id === "playlists"}
            <h2>Playlists</h2>
            <ul class="mini">
              {#each libState.playlists.slice(0, 8) as pl (pl.id)}
                <li><button onclick={() => go("playlists", pl.id)}><span class="ellipsis">{pl.name}</span><span class="dim small">{pl.smart ? "intelligente" : `${pl.tracks} titre(s)`}</span></button></li>
              {:else}
                <li class="dim small">Aucune playlist.</li>
              {/each}
            </ul>
          {:else if p.id === "favorites"}
            <h2>Favoris</h2>
            <p class="dim small">{favs.length} titre(s)</p>
            <div class="row">
              <Button variant="primary" disabled={!favs.length} onclick={() => playItems(favs.filter((x) => !x.missing).map(toItem))}><Heart size={14} /> Lire</Button>
              <Button variant="ghost" onclick={() => go("favorites")}>Voir</Button>
            </div>
          {:else if p.id === "stats"}
            <h2>Cette semaine</h2>
            {#if stats}
              <div class="kpis">
                <div><b>{stats.plays}</b><span class="dim">écoutes</span></div>
                <div><b>{formatDuration(stats.listened)}</b><span class="dim">d'écoute</span></div>
                <div><b class="ellipsis">{stats.topArtists[0]?.[0] ?? "—"}</b><span class="dim">artiste</span></div>
                <div><b>{stats.libraryTracks}</b><span class="dim">titres</span></div>
              </div>
            {/if}
          {:else if p.id === "visualizer"}
            <Visualizer />
          {:else if p.id === "shortcuts"}
            <div class="row wrap">
              <Button onclick={openFiles}><FolderOpen size={14} /> Ouvrir</Button>
              <Button onclick={shuffleAll}><Shuffle size={14} /> Tout en aléatoire</Button>
              <Button onclick={() => go("library")}><Library size={14} /> Bibliothèque</Button>
              <Button onclick={() => go("downloads")}><Download size={14} /> Télécharger</Button>
            </div>
          {/if}
        </div>
      </article>
    {/each}
  </div>
</section>

<Modal bind:open={saveOpen} title="Enregistrer la disposition">
  <form class="row" onsubmit={(e) => { e.preventDefault(); saveLayout(saveName.trim()); saveOpen = false; }}>
    <input type="text" bind:value={saveName} required placeholder="Nom de la disposition" aria-label="Nom de la disposition" />
    <Button type="submit" variant="primary">Enregistrer</Button>
  </form>
</Modal>

<style>
  .home { display: flex; flex-direction: column; gap: var(--space-3); }
  header { display: flex; align-items: center; gap: var(--space-2); flex-wrap: wrap; }
  header h1 { margin-right: auto; font-size: calc(var(--font-size-base) * 28 / 14); }
  .hint { margin: 0; font-size: calc(var(--font-size-base) * 12 / 14); }
  .hidden-list { display: flex; align-items: center; gap: var(--space-2); flex-wrap: wrap; font-size: calc(var(--font-size-base) * 12 / 14); }
  .grid { display: grid; grid-template-columns: repeat(12, minmax(0, 1fr)); grid-auto-rows: var(--row); gap: var(--space-3); }
  .widget { position: relative; min-width: 0; min-height: 0; overflow: hidden; background: var(--surface-2); border-radius: var(--radius-l); border: 1px solid transparent; background-image: var(--panel-overlay); box-shadow: var(--edge); display: flex; flex-direction: column; }
  .editing .widget { border: 1px dashed var(--c-accent); }
  .editing .widget:focus-visible { outline: 2px solid var(--c-focus); }
  .whead { display: flex; align-items: center; justify-content: space-between; gap: var(--space-2); padding: var(--space-1) var(--space-2) var(--space-1) var(--space-3); background: var(--c-accent); color: var(--c-accent-text); font-size: calc(var(--font-size-base) * 12 / 14); font-weight: 600; cursor: grab; touch-action: none; }
  .whead :global(button) { color: var(--c-accent-text); }
  .resize { position: absolute; right: 0; bottom: 0; width: 18px; height: 18px; cursor: nwse-resize; background: linear-gradient(135deg, transparent 50%, var(--c-accent) 50%); z-index: 2; touch-action: none; }
  .wbody { flex: 1; min-height: 0; padding: var(--space-3) var(--space-4); display: flex; flex-direction: column; gap: var(--space-2); overflow: hidden; }
  h2 { font-size: var(--font-size-base); margin: 0; }
  .small { font-size: calc(var(--font-size-base) * 12 / 14); margin: 0; }
  .np { display: flex; align-items: center; gap: var(--space-4); height: 100%; min-width: 0; }
  .npm { display: flex; flex-direction: column; gap: 2px; min-width: 0; }
  .npm .t { font-size: calc(var(--font-size-base) * 18 / 14); font-weight: 600; font-family: var(--font-display); }
  .ctrl { display: flex; gap: var(--space-1); margin-top: var(--space-2); }
  .wbody :global(.shelf-menu) { flex: 1; min-height: 0; display: flex; }
  .shelf { list-style: none; margin: 0; padding: 0; display: grid; grid-auto-flow: column; grid-auto-columns: max-content; gap: var(--space-2); overflow-x: auto; flex: 1; min-width: 0; }
  .card { display: flex; flex-direction: column; gap: 2px; border: 0; background: transparent; text-align: left; padding: var(--space-1); border-radius: var(--radius-m); cursor: pointer; max-width: 140px; }
  .card:hover { background: var(--surface); }
  .mosaic { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); border-radius: var(--radius-m); overflow: hidden; }
  .mosaic :global(.cover) { border-radius: 0; }
  .mosaic :global(.cover:only-child) { grid-column: span 2; }
  .ct { font-weight: 600; font-size: calc(var(--font-size-base) * 13 / 14); }
  .cs { font-size: calc(var(--font-size-base) * 12 / 14); }
  .mini { list-style: none; margin: 0; padding: 0; overflow: auto; }
  .mini button { width: 100%; display: flex; justify-content: space-between; gap: var(--space-2); border: 0; background: transparent; padding: var(--space-1) var(--space-2); border-radius: var(--radius-s); cursor: pointer; text-align: left; }
  .mini button:hover { background: var(--surface); }
  .kpis { display: grid; grid-template-columns: 1fr 1fr; gap: var(--space-2); }
  .kpis div { display: flex; flex-direction: column; min-width: 0; }
  .kpis b { font-size: calc(var(--font-size-base) * 18 / 14); font-family: var(--font-display); }
  .kpis span { font-size: calc(var(--font-size-base) * 12 / 14); }
  .row { display: flex; gap: var(--space-2); align-items: center; }
  .wrap { flex-wrap: wrap; }
  .row input { flex: 1; }
</style>
