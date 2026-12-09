<script lang="ts">
  import Cover from "./Cover.svelte";
  import TrackMenu, { type GroupEntry } from "./TrackMenu.svelte";
  import { lib, libState, type Group, type TrackFilter } from "./library.svelte";
  import { go, openLibrary } from "./nav.svelte";
  import { SIDE_FILTERS, sideRows, type SideFilter, type SideRow } from "./sideLibrary";

  // The library under the navigation of the Ondify shell: playlists, artists and genres, a click away.
  let filter = $state<SideFilter>("all");
  let artists = $state<Group[]>([]);
  let genres = $state<Group[]>([]);
  $effect(() => {
    void libState.version;
    Promise.all([lib.groups("artist"), lib.groups("genre")])
      .then(([a, g]) => ((artists = a), (genres = g)))
      .catch(() => ((artists = []), (genres = [])));
  });
  const rows = $derived(sideRows(filter, { playlists: libState.playlists, artists, genres }));

  const filterOf = (r: SideRow): TrackFilter => (r.kind === "artist" ? { artist: r.label } : { genre: r.label });
  function open(r: SideRow) {
    if (r.playlistId !== undefined) go("playlists", r.playlistId);
    else openLibrary({ title: r.label, sub: r.meta, filter: filterOf(r) });
  }

  /** The row under the pointer, for the right-click menu: it stands for all its tracks. */
  function findRow(target: HTMLElement): GroupEntry | null {
    const r = rows[Number(target.closest<HTMLElement>("[data-side-row]")?.dataset.sideRow)];
    if (!r) return null;
    const id = r.playlistId;
    return { load: () => (id !== undefined ? lib.playlistTracks(id) : lib.tracks(filterOf(r))) };
  }
</script>

<section class="library" aria-labelledby="side-library-title">
  <h2 id="side-library-title">Bibliothèque</h2>
  <div class="filters" role="group" aria-label="Afficher dans la bibliothèque">
    {#each SIDE_FILTERS as f (f.id)}
      <button class="filter" aria-pressed={filter === f.id} onclick={() => (filter = f.id)}>{f.label}</button>
    {/each}
  </div>
  <TrackMenu class="side-library-menu" find={findRow}>
    <ul>
      {#each rows as r, i (r.kind + r.label)}
        <li data-side-row={i}>
          <button class="row" class:round={r.round} onclick={() => open(r)} title={r.label}>
            <Cover path={r.cover} size={44} seed={r.label} title={r.label} />
            <span class="names"><span class="t ellipsis">{r.label}</span><span class="m ellipsis">{r.meta}</span></span>
          </button>
        </li>
      {:else}
        <li class="empty">Rien pour l'instant.</li>
      {/each}
    </ul>
  </TrackMenu>
</section>

<style>
  .library { flex: 1 1 0; min-height: 0; display: flex; flex-direction: column; gap: var(--space-2); margin-top: var(--space-4); }
  h2 { margin: 0; padding: 0 var(--space-3); font-size: var(--font-size-base); font-weight: 500; color: var(--on-glass-dim); }
  .filters { display: flex; flex-wrap: wrap; gap: var(--space-1) var(--space-3); padding: 0 var(--space-3) var(--space-1); }
  .filter { padding: 0; border: 0; background: none; color: var(--on-glass-dim); font: inherit; cursor: pointer; }
  .filter:hover { color: var(--c-text); }
  .filter[aria-pressed="true"] { color: var(--c-text); font-weight: 500; text-decoration: underline; text-underline-offset: 6px; }
  .library :global(.side-library-menu) { flex: 1 1 0; min-height: 0; overflow: hidden auto; }
  ul { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 2px; }
  .row {
    width: 100%;
    display: flex;
    align-items: center;
    gap: var(--space-3);
    padding: var(--space-1) var(--space-2);
    border: 0;
    border-radius: var(--nav-radius);
    background: transparent;
    color: inherit;
    font: inherit;
    text-align: left;
    cursor: pointer;
    transition: background var(--dur-fast);
  }
  .row:hover { background: var(--nav-hover-bg); }
  .round :global(.cover) { border-radius: 50%; }
  .names { min-width: 0; display: flex; flex-direction: column; }
  .t { font-weight: 500; }
  .m, .empty { font-size: calc(var(--font-size-base) * 12 / 14); color: var(--on-glass-dim); }
  .empty { padding: 0 var(--space-3); }
</style>
