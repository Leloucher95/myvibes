<script lang="ts">
  import { Plus, Sparkles, ArrowLeft, Play, Pencil, Trash2, Shuffle } from "@lucide/svelte";
  import TrackList from "../TrackList.svelte";
  import TrackMenu, { type GroupEntry } from "../TrackMenu.svelte";
  import SmartEditor from "../SmartEditor.svelte";
  import Cover from "../Cover.svelte";
  import Modal from "../ui/Modal.svelte";
  import Button from "../ui/Button.svelte";
  import IconButton from "../ui/IconButton.svelte";
  import { lib, libState, refreshPlaylists, toItem, type Track } from "../library.svelte";
  import { nav, go } from "../nav.svelte";
  import { player } from "../api";
  import { formatDuration } from "../format";
  import { toast } from "../toast.svelte";

  let tracks = $state<Track[]>([]);
  let smartOpen = $state(false);
  let editingSmart = $state(false);
  let nameOpen = $state(false);
  let confirmOpen = $state(false);
  let nameValue = $state("");

  const current = $derived(libState.playlists.find((p) => p.id === nav.playlistId) ?? null);

  $effect(() => {
    void libState.version;
    const id = nav.playlistId;
    if (id !== null) lib.playlistTracks(id).then((t) => (tracks = t)).catch((e) => toast(String(e), "error"));
  });

  function playAll(shuffle = false) {
    const items = tracks.filter((t) => !t.missing).map(toItem);
    if (!items.length) return;
    player({ type: "shuffle", on: shuffle });
    player({ type: "setQueue", items, start: shuffle ? Math.floor(Math.random() * items.length) : 0, play: true });
  }

  async function saveName(e: SubmitEvent) {
    e.preventDefault();
    try {
      if (current) await lib.updatePlaylist(current.id, nameValue, current.smart);
      else go("playlists", await lib.createPlaylist(nameValue));
      await refreshPlaylists();
      nameOpen = false;
    } catch (err) {
      toast(String(err), "error");
    }
  }

  async function remove() {
    if (!current) return;
    await lib.deletePlaylist(current.id);
    confirmOpen = false;
    go("playlists");
    await refreshPlaylists();
  }

  /** The card under the pointer, for the right-click menu: its tracks, smart playlists included. */
  function findCard(target: HTMLElement): GroupEntry | null {
    const id = Number(target.closest<HTMLElement>("[data-playlist]")?.dataset.playlist);
    return Number.isInteger(id) ? { load: () => lib.playlistTracks(id) } : null;
  }

  async function removeTrack(index: number) {
    if (!current) return;
    const ids = tracks.filter((_, i) => i !== index).map((t) => t.id);
    await lib.setPlaylistOrder(current.id, ids);
    libState.version++;
  }
</script>

{#if current}
  <section class="detail">
    <header>
      <IconButton label="Retour aux playlists" onclick={() => go("playlists")}><ArrowLeft size={18} /></IconButton>
      <Cover path={current.cover} size={96} seed={current.name} title={current.name} />
      <div class="info">
        <p class="kind dim">{current.smart ? "Playlist intelligente" : "Playlist"}</p>
        <h1>{current.name}</h1>
        <p class="dim">{tracks.length} titre(s) · {formatDuration(tracks.reduce((s, t) => s + t.duration, 0))}</p>
      </div>
      <div class="actions">
        <Button variant="primary" onclick={() => playAll()}><Play size={16} /> Lire</Button>
        <Button onclick={() => playAll(true)}><Shuffle size={16} /> Aléatoire</Button>
        <IconButton
          label="Modifier"
          onclick={() => {
            if (current.smart) { editingSmart = true; smartOpen = true; }
            else { nameValue = current.name; nameOpen = true; }
          }}
        ><Pencil size={16} /></IconButton>
        <IconButton label="Supprimer la playlist" onclick={() => (confirmOpen = true)}><Trash2 size={16} /></IconButton>
      </div>
    </header>
    {#if tracks.length === 0}
      <p class="dim">
        {current.smart ? "Aucun titre ne correspond aux règles pour l'instant." : "Playlist vide : clic droit sur un titre → « Ajouter à une playlist »."}
      </p>
    {:else}
      <div class="list">
        <TrackList {tracks} label={current.name} playlistId={current.smart ? null : current.id} onRemove={current.smart ? undefined : removeTrack} />
      </div>
    {/if}
  </section>
{:else}
  <section>
    <header class="top">
      <h1>Playlists</h1>
      <Button onclick={() => { nameValue = ""; nameOpen = true; }}><Plus size={16} /> Nouvelle playlist</Button>
      <Button onclick={() => { editingSmart = false; smartOpen = true; }}><Sparkles size={16} /> Playlist intelligente</Button>
    </header>
    {#if libState.playlists.length === 0}
      <p class="dim">Aucune playlist pour l'instant.</p>
    {:else}
      <TrackMenu find={findCard}>
      <ul class="grid">
        {#each libState.playlists as p (p.id)}
          <li>
            <button class="card" data-playlist={p.id} onclick={() => go("playlists", p.id)}>
              <Cover path={p.cover} size={160} seed={p.name} title={p.name} />
              <span class="ct ellipsis">{#if p.smart}<Sparkles size={12} />{/if} {p.name}</span>
              <span class="cs dim">{p.smart ? "Intelligente" : `${p.tracks} titre(s)`}</span>
            </button>
          </li>
        {/each}
      </ul>
      </TrackMenu>
    {/if}
  </section>
{/if}

<SmartEditor bind:open={smartOpen} playlist={editingSmart ? current : null} onsaved={(id) => { go("playlists", id); libState.version++; }} />

<Modal bind:open={nameOpen} title={current ? "Renommer la playlist" : "Nouvelle playlist"}>
  <form class="row" onsubmit={saveName}>
    <input type="text" bind:value={nameValue} required aria-label="Nom de la playlist" />
    <Button type="submit" variant="primary">{current ? "Renommer" : "Créer"}</Button>
  </form>
</Modal>

<Modal bind:open={confirmOpen} title="Supprimer « {current?.name} » ?" description="La playlist est supprimée. Les morceaux restent dans votre bibliothèque et sur le disque.">
  <div class="row end">
    <Button variant="ghost" onclick={() => (confirmOpen = false)}>Annuler</Button>
    <Button variant="danger" onclick={remove}>Supprimer</Button>
  </div>
</Modal>

<style>
  section { height: 100%; display: flex; flex-direction: column; gap: var(--space-4); min-height: 0; }
  h1 { font-size: calc(var(--font-size-base) * 28 / 14); }
  .top { display: flex; align-items: center; gap: var(--space-3); }
  .top h1 { margin-right: auto; }
  .detail header { display: flex; align-items: center; gap: var(--space-4); flex-wrap: wrap; }
  .info { flex: 1; min-width: 0; }
  .info p { margin: 0; }
  .kind { font-size: calc(var(--font-size-base) * 11 / 14); text-transform: uppercase; letter-spacing: 0.06em; }
  .actions { display: flex; align-items: center; gap: var(--space-2); }
  .list { flex: 1; min-height: 0; }
  .grid { list-style: none; margin: 0; padding: 0; display: grid; grid-template-columns: repeat(auto-fill, minmax(172px, 1fr)); gap: var(--space-4); }
  .card { width: 100%; display: flex; flex-direction: column; gap: var(--space-1); border: 0; background: transparent; text-align: left; padding: var(--space-2); border-radius: var(--radius-m); cursor: pointer; }
  .card:hover { background: var(--surface-2); }
  .card :global(.cover) { width: 100% !important; height: auto !important; aspect-ratio: 1; }
  .ct { font-weight: 600; margin-top: var(--space-1); display: flex; align-items: center; gap: var(--space-1); }
  .cs { font-size: calc(var(--font-size-base) * 12 / 14); }
  .row { display: flex; gap: var(--space-2); }
  .row input { flex: 1; }
  .end { justify-content: flex-end; }
</style>
