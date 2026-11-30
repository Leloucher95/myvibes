<script lang="ts">
  import { ContextMenu } from "bits-ui";
  import { Heart, Play, Pause, ListPlus, ListEnd, Pencil, Trash2, Plus, ChevronRight } from "@lucide/svelte";
  import VirtualList from "./ui/VirtualList.svelte";
  import Cover from "./Cover.svelte";
  import EditTrack from "./EditTrack.svelte";
  import Modal from "./ui/Modal.svelte";
  import Button from "./ui/Button.svelte";
  import { player } from "./api";
  import { ps } from "./player.svelte";
  import { lib, libState, toItem, refreshPlaylists, type Track } from "./library.svelte";
  import { formatTime, quality } from "./format";
  import { toast } from "./toast.svelte";

  let {
    tracks,
    label,
    playlistId = null,
    onRemove,
  }: { tracks: Track[]; label: string; playlistId?: number | null; onRemove?: (index: number) => void } = $props();

  let list: VirtualList<Track>;
  let focused = $state(0);
  let menuIndex = $state<number | null>(null);
  let editOpen = $state(false);
  let newOpen = $state(false);
  let newName = $state("");
  const menuTrack = $derived(menuIndex !== null ? tracks[menuIndex] : null);

  function play(i: number) {
    const playable = tracks.filter((t) => !t.missing);
    const start = playable.indexOf(tracks[i]);
    if (start < 0) return toast("Ce fichier est introuvable sur le disque.", "error");
    player({ type: "setQueue", items: playable.map(toItem), start, play: true });
  }

  async function toggleFav(t: Track) {
    await lib.setFavorite(t.id, !t.favorite);
    t.favorite = !t.favorite;
  }

  async function addTo(id: number, t: Track) {
    await lib.addToPlaylist(id, [t.id]);
    await refreshPlaylists();
    toast("Ajouté à la playlist.", "success");
  }

  async function createWith(e: SubmitEvent) {
    e.preventDefault();
    if (!menuTrack) return;
    try {
      const id = await lib.createPlaylist(newName);
      await addTo(id, menuTrack);
      newOpen = false;
      newName = "";
    } catch (err) {
      toast(String(err), "error");
    }
  }

  function focusRow(i: number) {
    focused = Math.max(0, Math.min(tracks.length - 1, i));
    list.scrollToIndex(focused);
    requestAnimationFrame(() => document.querySelector<HTMLElement>(`[data-track-index="${focused}"]`)?.focus());
  }

  function onKey(e: KeyboardEvent, i: number) {
    if (e.key === "ArrowDown") { e.preventDefault(); focusRow(i + 1); }
    else if (e.key === "ArrowUp") { e.preventDefault(); focusRow(i - 1); }
    else if (e.key === "Home") { e.preventDefault(); focusRow(0); }
    else if (e.key === "End") { e.preventDefault(); focusRow(tracks.length - 1); }
    else if (e.key === "Enter") { e.preventDefault(); play(i); }
  }
</script>

<div class="tracks">
  <div class="head" aria-hidden="true">
    <span>Titre</span><span>Album</span><span>Qualité</span><span class="r">Durée</span><span></span>
  </div>
  <ContextMenu.Root onOpenChange={(o) => { if (!o) menuIndex = null; }}>
    <ContextMenu.Trigger
      class="trigger"
      oncontextmenu={(e: MouseEvent) => {
        const el = (e.target as HTMLElement).closest<HTMLElement>("[data-track-index]");
        if (!el) { e.preventDefault(); return; }
        menuIndex = Number(el.dataset.trackIndex);
      }}
    >
      <VirtualList bind:this={list} items={tracks} rowHeight={52} {label}>
        {#snippet row(t, i)}
          {@const q = quality(t)}
          {@const current = ps.current?.trackId === t.id}
          {@const playing = current && ps.status === "playing"}
          <div
            class="track"
            class:missing={t.missing}
            class:playing={current}
            data-track-index={i}
            tabindex={i === focused ? 0 : -1}
            role="button"
            aria-label="{t.title}, {t.artist}{t.missing ? ', fichier introuvable' : ''}"
            ondblclick={() => play(i)}
            onkeydown={(e) => onKey(e, i)}
            onfocus={() => (focused = i)}
          >
            <span class="main">
              <span class="art">
                <Cover path={t.cover} size={36} />
                {#if playing}<span class="bars" aria-hidden="true"><i></i><i></i><i></i></span>{/if}
                <!-- Single-click play on the cover; the row itself still plays on double-click or Enter. -->
                <button
                  class="play-over"
                  tabindex="-1"
                  aria-label={playing ? "Pause" : `Lire ${t.title}`}
                  onclick={() => (current ? player({ type: "toggle" }) : play(i))}
                >
                  {#if playing}<Pause size={16} fill="currentColor" />{:else}<Play size={16} fill="currentColor" />{/if}
                </button>
              </span>
              <span class="meta">
                <span class="t ellipsis">{t.title}</span>
                <span class="a ellipsis dim">{t.artist}{t.missing ? " · introuvable" : ""}</span>
              </span>
            </span>
            <span class="album ellipsis dim">{t.album}</span>
            <span class="q dim" title={q.detail}>
              {q.codec}{#if q.hiRes}<b class="hires">Hi-Res</b>{/if}{#if q.surround}<b class="sur">{q.surround}</b>{/if}
            </span>
            <span class="r dim time">{formatTime(t.duration)}</span>
            <button class="fav" class:on={t.favorite} aria-label={t.favorite ? "Retirer des favoris" : "Ajouter aux favoris"} aria-pressed={t.favorite} tabindex="-1" onclick={() => toggleFav(t)}>
              <Heart size={15} fill={t.favorite ? "currentColor" : "none"} />
            </button>
          </div>
        {/snippet}
      </VirtualList>
    </ContextMenu.Trigger>
    <ContextMenu.Portal>
      <ContextMenu.Content class="menu">
        {#if menuTrack && menuIndex !== null}
          {@const t = menuTrack}
          {@const idx = menuIndex}
          <ContextMenu.Item class="mi" onSelect={() => play(idx)}><Play size={14} /> Lire</ContextMenu.Item>
          <ContextMenu.Item class="mi" onSelect={() => player({ type: "playNext", items: [toItem(t)] })}><ListPlus size={14} /> Lire ensuite</ContextMenu.Item>
          <ContextMenu.Item class="mi" onSelect={() => player({ type: "append", items: [toItem(t)] })}><ListEnd size={14} /> Ajouter à la file</ContextMenu.Item>
          <ContextMenu.Sub>
            <ContextMenu.SubTrigger class="mi"><Plus size={14} /> Ajouter à une playlist <ChevronRight size={14} class="push" /></ContextMenu.SubTrigger>
            <ContextMenu.SubContent class="menu">
              <ContextMenu.Item class="mi" onSelect={() => (newOpen = true)}>Nouvelle playlist…</ContextMenu.Item>
              {#each libState.playlists.filter((p) => !p.smart) as pl (pl.id)}
                <ContextMenu.Item class="mi" onSelect={() => addTo(pl.id, t)}>{pl.name}</ContextMenu.Item>
              {/each}
            </ContextMenu.SubContent>
          </ContextMenu.Sub>
          <ContextMenu.Item class="mi" onSelect={() => toggleFav(t)}><Heart size={14} /> {t.favorite ? "Retirer des favoris" : "Ajouter aux favoris"}</ContextMenu.Item>
          <ContextMenu.Separator class="sep" />
          <ContextMenu.Item class="mi" onSelect={() => (editOpen = true)}><Pencil size={14} /> Modifier les informations…</ContextMenu.Item>
          {#if playlistId !== null && onRemove}
            <ContextMenu.Item class="mi danger" onSelect={() => onRemove(idx)}><Trash2 size={14} /> Retirer de la playlist</ContextMenu.Item>
          {/if}
        {/if}
      </ContextMenu.Content>
    </ContextMenu.Portal>
  </ContextMenu.Root>
</div>

<EditTrack bind:open={editOpen} track={menuTrack} />

<Modal bind:open={newOpen} title="Nouvelle playlist">
  <form class="new" onsubmit={createWith}>
    <input type="text" placeholder="Nom de la playlist" bind:value={newName} required aria-label="Nom de la playlist" />
    <Button type="submit" variant="primary">Créer</Button>
  </form>
</Modal>

<style>
  .tracks { display: flex; flex-direction: column; height: 100%; min-height: 0; }
  :global(.trigger) { flex: 1; min-height: 0; display: block; }
  .head, .track {
    display: grid;
    grid-template-columns: minmax(200px, 3fr) minmax(120px, 2fr) 170px 56px 36px;
    align-items: center;
    gap: var(--space-3);
    padding: 0 var(--space-3);
  }
  .head { font-size: calc(var(--font-size-base) * 11 / 14); text-transform: uppercase; letter-spacing: 0.06em; color: var(--c-text-dim); height: 32px; border-bottom: 1px solid var(--c-border); }
  .track {
    height: 100%;
    line-height: 1.3; /* fixed-height rows: the user's line height must not push the second line out */
    border-radius: var(--radius-s);
    cursor: pointer;
    transition: background-color var(--dur-fast) ease-out;
  }
  .track:hover, .track:focus-visible { background: color-mix(in srgb, var(--c-accent) 12%, var(--surface-2)); }
  .art { position: relative; flex: none; display: grid; }
  .play-over {
    position: absolute;
    inset: 0;
    display: grid;
    place-items: center;
    border: 0;
    border-radius: var(--radius-s);
    background: color-mix(in srgb, var(--c-bg) 55%, transparent);
    color: var(--c-text);
    cursor: pointer;
    opacity: 0;
    transform: scale(0.8);
    transition: opacity var(--dur-fast) ease-out, transform var(--dur-med) ease-out;
  }
  .track:hover .play-over, .track:focus-visible .play-over { opacity: 1; transform: none; }
  .missing .play-over { display: none; }
  /* Now playing: three bars over the cover, hidden by the play/pause button on hover. */
  .bars {
    position: absolute;
    inset: 0;
    display: flex;
    align-items: flex-end;
    justify-content: center;
    gap: 2px;
    padding-bottom: var(--space-2);
    border-radius: var(--radius-s);
    background: color-mix(in srgb, var(--c-bg) 55%, transparent);
  }
  .bars i { width: 3px; height: 40%; border-radius: 1px; background: var(--c-accent); animation: bar calc(var(--dur-med) * 3) ease-in-out infinite alternate; }
  .bars i:nth-child(2) { animation-delay: calc(var(--dur-med) * -1); }
  .bars i:nth-child(3) { animation-delay: calc(var(--dur-med) * -2); }
  @keyframes bar { to { height: 75%; } }
  .track:focus-visible { outline-offset: -2px; }
  .playing .t { color: var(--c-accent); font-weight: 600; }
  .missing { opacity: 0.45; }
  .main { display: flex; align-items: center; gap: var(--space-3); min-width: 0; }
  .meta { display: flex; flex-direction: column; min-width: 0; }
  .a, .album, .q, .time { font-size: calc(var(--font-size-base) * 12 / 14); }
  .q { white-space: nowrap; overflow: hidden; }
  .r { text-align: right; }
  .time { font-variant-numeric: tabular-nums; }
  .q b { font-size: calc(var(--font-size-base) * 10 / 14); font-weight: 600; margin-left: var(--space-1); padding: 1px 4px; border-radius: 4px; border: 1px solid currentColor; }
  .hires { color: var(--c-accent); }
  .sur { color: var(--c-success); }
  .fav { border: 0; background: transparent; color: var(--c-text-dim); cursor: pointer; display: grid; place-items: center; width: 28px; height: 28px; border-radius: 50%; }
  .fav:hover { color: var(--c-text); }
  .fav.on { color: var(--c-accent); }
  :global(.menu) {
    min-width: 220px;
    background: color-mix(in srgb, var(--c-surface-2) var(--raised), transparent);
    backdrop-filter: var(--backdrop);
    border: 1px solid var(--c-border);
    border-radius: var(--radius-m);
    box-shadow: var(--shadow), var(--edge);
    padding: var(--space-1);
    z-index: 60;
    max-height: 60vh;
    overflow: auto;
  }
  :global(.mi) { display: flex; align-items: center; gap: var(--space-2); padding: var(--space-2) var(--space-3); border-radius: var(--radius-s); cursor: pointer; outline: none; }
  :global(.mi[data-highlighted]) { background: var(--c-accent); color: var(--c-accent-text); }
  :global(.mi.danger) { color: var(--c-danger); }
  :global(.mi .push) { margin-left: auto; }
  :global(.sep) { height: 1px; background: var(--c-border); margin: var(--space-1) 0; }
  .new { display: flex; gap: var(--space-2); }
  .new input { flex: 1; }
</style>
