<script lang="ts">
  import { Tabs } from "bits-ui";
  import { open } from "@tauri-apps/plugin-dialog";
  import { Search, ArrowLeft, Play, FolderPlus } from "@lucide/svelte";
  import TrackList from "../TrackList.svelte";
  import TrackMenu, { type GroupEntry } from "../TrackMenu.svelte";
  import Cover from "../Cover.svelte";
  import { coverArt } from "../genCover";
  import Button from "../ui/Button.svelte";
  import IconButton from "../ui/IconButton.svelte";
  import { lib, libState, toItem, type Track, type Album, type Group, type TrackFilter } from "../library.svelte";
  import { player } from "../api";
  import { formatDuration } from "../format";
  import { toast } from "../toast.svelte";
  import { nav, type LibraryDetail } from "../nav.svelte";
  import { shownShell } from "../appearance.svelte";

  let tab = $state("tracks");
  let tracks = $state<Track[]>([]);
  let albums = $state<Album[]>([]);
  let groups = $state<Group[]>([]);
  let loading = $state(true);

  // Reload when the tab, the search or the library changes.
  $effect(() => {
    const v = libState.version;
    const q = nav.libraryQuery;
    const t = tab;
    const d = nav.libraryDetail;
    void v;
    const handle = setTimeout(() => load(t, q, d), q ? 150 : 0);
    return () => clearTimeout(handle);
  });

  async function load(t: string, q: string, d: LibraryDetail | null) {
    loading = true;
    try {
      if (d) tracks = await lib.tracks({ ...d.filter, query: q });
      else if (t === "tracks") tracks = await lib.tracks({ query: q });
      else if (t === "albums") albums = await lib.albums();
      else groups = await lib.groups(t === "artists" ? "artist" : "genre");
    } catch (e) {
      toast(String(e), "error");
    } finally {
      loading = false;
    }
  }

  const needle = $derived(nav.libraryQuery.trim().toLowerCase());
  const shownAlbums = $derived(needle ? albums.filter((a) => `${a.album} ${a.artist}`.toLowerCase().includes(needle)) : albums);
  const shownGroups = $derived(needle ? groups.filter((g) => g.name.toLowerCase().includes(needle)) : groups);

  const albumFilter = (a: Album): TrackFilter => ({ album: a.album, albumArtist: a.artist });
  const groupFilter = (g: Group): TrackFilter => (tab === "artists" ? { artist: g.name } : { genre: g.name });

  /** The card under the pointer, for the right-click menu: it stands for all its tracks. */
  function findCard(target: HTMLElement): GroupEntry | null {
    const card = target.closest<HTMLElement>("[data-card]");
    if (!card) return null;
    const i = Number(card.dataset.card);
    const filter = tab === "albums" ? shownAlbums[i] && albumFilter(shownAlbums[i]) : shownGroups[i] && groupFilter(shownGroups[i]);
    return filter ? { load: () => lib.tracks(filter) } : null;
  }

  async function addFolder() {
    const dir = await open({ directory: true, title: "Choisir un dossier de musique" });
    if (typeof dir === "string") {
      await lib.addFolder(dir);
      toast("Analyse du dossier en cours…");
    }
  }

  function playAll() {
    const items = tracks.filter((t) => !t.missing).map(toItem);
    if (items.length) player({ type: "setQueue", items, start: 0, play: true });
  }
</script>

<section class="lib">
  <header>
    {#if nav.libraryDetail}
      <IconButton label="Retour" onclick={() => (nav.libraryDetail = null)}><ArrowLeft size={18} /></IconButton>
      <div class="title">
        <h1>{nav.libraryDetail.title}</h1>
        <p class="dim">{nav.libraryDetail.sub}</p>
      </div>
      <Button variant="primary" onclick={playAll}><Play size={16} /> Tout lire</Button>
    {:else}
      <h1>Bibliothèque</h1>
    {/if}
    <!-- The Ondify shell has its search field at the top of every page (App.svelte). -->
    {#if shownShell() !== "ondify"}
      <label class="search">
        <Search size={16} aria-hidden="true" />
        <input type="search" placeholder="Rechercher un titre, un artiste, un album, un genre…" bind:value={nav.libraryQuery} aria-label="Rechercher dans la bibliothèque" />
      </label>
    {/if}
  </header>

  {#if libState.scanning}
    <p class="scan dim" role="status">
      Analyse : {libState.scanDone} / {libState.scanTotal || "…"} {libState.scanCurrent ? `— ${libState.scanCurrent}` : ""}
    </p>
  {/if}

  {#if nav.libraryDetail}
    <div class="fill"><TrackList {tracks} label={nav.libraryDetail.title} /></div>
  {:else}
    <Tabs.Root bind:value={tab} class="tabs">
      <Tabs.List class="tablist" aria-label="Vues de la bibliothèque">
        <Tabs.Trigger value="tracks" class="tab">Titres</Tabs.Trigger>
        <Tabs.Trigger value="albums" class="tab">Albums</Tabs.Trigger>
        <Tabs.Trigger value="artists" class="tab">Artistes</Tabs.Trigger>
        <Tabs.Trigger value="genres" class="tab">Genres</Tabs.Trigger>
      </Tabs.List>

      <Tabs.Content value="tracks" class="fill">
        {#if !loading && tracks.length === 0 && !nav.libraryQuery}
          <div class="empty">
            <p>Votre bibliothèque est vide.</p>
            <Button variant="primary" onclick={addFolder}><FolderPlus size={16} /> Ajouter un dossier de musique</Button>
          </div>
        {:else}
          <p class="count dim">{tracks.length} titre(s)</p>
          <div class="fill"><TrackList {tracks} label="Titres de la bibliothèque" /></div>
        {/if}
      </Tabs.Content>

      <Tabs.Content value="albums" class="fill scroll">
        <TrackMenu find={findCard}>
        <ul class="grid" aria-label="Albums">
          {#each shownAlbums as a, i (a.album + a.artist)}
            <li>
              <button class="card" data-card={i} onclick={() => (nav.libraryDetail = { title: a.album, sub: `${a.artist}${a.year ? ` · ${a.year}` : ""} · ${a.tracks} titre(s) · ${formatDuration(a.duration)}`, filter: albumFilter(a) })}>
                <Cover path={a.cover} size={160} {...coverArt({ title: "", artist: a.artist, album: a.album })} />
                <span class="ct ellipsis">{a.album}</span>
                <span class="cs ellipsis dim">{a.artist}{a.year ? ` · ${a.year}` : ""}</span>
              </button>
            </li>
          {/each}
        </ul>
        </TrackMenu>
      </Tabs.Content>

      {#each ["artists", "genres"] as kind (kind)}
        <Tabs.Content value={kind} class="fill scroll">
          <TrackMenu find={findCard}>
          <ul class="grid" aria-label={kind === "artists" ? "Artistes" : "Genres"}>
            {#each shownGroups as g, i (g.name)}
              <li>
                <button class="card" data-card={i} onclick={() => (nav.libraryDetail = { title: g.name, sub: `${g.tracks} titre(s) · ${g.albums} album(s)`, filter: groupFilter(g) })}>
                  <Cover path={g.cover} size={160} seed={g.name} title={g.name} />
                  <span class="ct ellipsis">{g.name}</span>
                  <span class="cs dim">{g.tracks} titre(s)</span>
                </button>
              </li>
            {/each}
          </ul>
          </TrackMenu>
        </Tabs.Content>
      {/each}
    </Tabs.Root>
  {/if}
</section>

<style>
  .lib { height: 100%; display: flex; flex-direction: column; gap: var(--space-3); min-height: 0; }
  header { display: flex; align-items: center; gap: var(--space-3); flex-wrap: wrap; }
  h1 { font-size: calc(var(--font-size-base) * 28 / 14); }
  .title { flex: 1; min-width: 0; }
  .title p { margin: 0; }
  .search { margin-left: auto; display: flex; align-items: center; gap: var(--space-2); color: var(--c-text-dim); }
  .search input { width: 340px; }
  .scan { margin: 0; font-size: calc(var(--font-size-base) * 12 / 14); }
  .count { margin: var(--space-2) 0; font-size: calc(var(--font-size-base) * 12 / 14); }
  :global(.tabs) { flex: 1; display: flex; flex-direction: column; min-height: 0; }
  :global(.tablist) { display: flex; gap: var(--space-1); border-bottom: 1px solid var(--c-border); }
  :global(.tab) { border: 0; background: transparent; padding: var(--space-2) var(--space-3); color: var(--c-text-dim); cursor: pointer; border-bottom: 2px solid transparent; margin-bottom: -1px; }
  :global(.tab[data-state="active"]) { color: var(--c-text); border-bottom-color: var(--c-accent); font-weight: 600; }
  :global(.fill) { flex: 1; min-height: 0; display: flex; flex-direction: column; }
  :global(.scroll) { overflow: auto; }
  .empty { display: flex; flex-direction: column; align-items: flex-start; gap: var(--space-3); padding: var(--space-5) 0; }
  .grid { list-style: none; margin: 0; padding: var(--space-3) 0; display: grid; grid-template-columns: repeat(auto-fill, minmax(172px, 1fr)); gap: var(--space-4); }
  .card { width: 100%; display: flex; flex-direction: column; gap: var(--space-1); border: 0; background: transparent; text-align: left; padding: var(--space-2); border-radius: var(--radius-m); cursor: pointer; }
  .card:hover { background: var(--surface-2); }
  .card :global(.cover) { width: 100% !important; height: auto !important; aspect-ratio: 1; }
  .ct { font-weight: 600; margin-top: var(--space-1); }
  .cs { font-size: calc(var(--font-size-base) * 12 / 14); }
</style>
