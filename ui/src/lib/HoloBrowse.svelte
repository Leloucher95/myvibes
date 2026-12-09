<script lang="ts" module>
  export type BrowseKind = "library" | "playlists" | "artists" | "albums" | "favorites" | "queue";
</script>

<script lang="ts">
  import { untrack } from "svelte";
  import { ArrowLeft, Play, Shuffle } from "@lucide/svelte";
  import Button from "./ui/Button.svelte";
  import IconButton from "./ui/IconButton.svelte";
  import Cover from "./Cover.svelte";
  import { coverSeed } from "./genCover";
  import TrackList from "./TrackList.svelte";
  import TrackMenu, { queueEntry, type GroupEntry } from "./TrackMenu.svelte";
  import { player } from "./api";
  import { playItems, queue } from "./player.svelte";
  import { lib, libState, playFrom, toItem, type Track } from "./library.svelte";
  import { formatTime } from "./format";

  // What the central frame of the Futuriste immersive mode lists: the library's own data, read by
  // the commands every other screen uses. Nothing here plays by itself: it asks the player.
  /** `pick`: an album or an artist to open at once (a card of the gallery was clicked). */
  let { kind, pick = null }: { kind: BrowseKind; pick?: { label: string; sub?: string } | null } = $props();

  /** A card that stands for several tracks (a playlist, an artist, an album). */
  interface Entry {
    label: string;
    sub: string;
    cover: string | null;
    load: () => Promise<Track[]>;
  }

  let query = $state("");
  let tracks = $state<Track[]>([]);
  let entries = $state<Entry[]>([]);
  let picked = $state<Entry | null>(null);
  let failed = $state("");

  const plural = (n: number, word: string) => `${n} ${word}${n > 1 ? "s" : ""}`;

  async function loadEntries(k: BrowseKind): Promise<Entry[]> {
    if (k === "playlists") {
      return libState.playlists.map((p) => ({ label: p.name, sub: p.smart ? "intelligente" : plural(p.tracks, "titre"), cover: p.cover, load: () => lib.playlistTracks(p.id) }));
    }
    if (k === "artists") {
      return (await lib.groups("artist")).map((g) => ({ label: g.name, sub: plural(g.tracks, "titre"), cover: g.cover, load: () => lib.tracks({ artist: g.name }) }));
    }
    return (await lib.albums()).map((a) => ({ label: a.album, sub: a.artist, cover: a.cover, load: () => lib.tracks({ album: a.album, albumArtist: a.artist }) }));
  }

  // A list changes with what is asked for; the search is debounced.
  $effect(() => {
    const k = kind;
    void libState.version;
    picked = null;
    failed = "";
    if (k === "queue") return;
    if (k === "library") {
      const q = query;
      const t = setTimeout(() => lib.tracks({ query: q }).then((r) => (tracks = r)).catch((e) => (failed = String(e))), 300);
      return () => clearTimeout(t);
    }
    if (k === "favorites") {
      void libState.favorites;
      lib.tracks({ favorites: true }).then((r) => (tracks = r)).catch((e) => (failed = String(e)));
      return;
    }
    loadEntries(k).then((r) => (entries = r)).catch((e) => (failed = String(e)));
  });

  $effect(() => {
    const p = pick;
    const found = p && entries.find((e) => e.label === p.label && (p.sub === undefined || e.sub === p.sub));
    if (found) untrack(() => open(found));
  });

  async function open(e: Entry) {
    try {
      tracks = await e.load();
      picked = e;
    } catch (err) {
      failed = String(err);
    }
  }

  function playAll(shuffled: boolean) {
    const playable = tracks.filter((t) => !t.missing);
    if (!playable.length) return;
    if (shuffled) player({ type: "shuffle", on: true });
    playItems(playable.map(toItem), shuffled ? Math.floor(Math.random() * playable.length) : 0);
  }

  /** The card under the pointer, for the right-click menu: it stands for all its tracks. */
  function findCard(target: HTMLElement): GroupEntry | null {
    const e = entries[Number(target.closest<HTMLElement>("[data-card]")?.dataset.card)];
    return e ? { load: e.load } : null;
  }

  const grouped = $derived(kind === "playlists" || kind === "artists" || kind === "albums");
  const LABEL: Record<BrowseKind, string> = { library: "Bibliothèque", playlists: "Playlists", artists: "Artistes", albums: "Albums", favorites: "Favoris", queue: "File d'attente" };
</script>

<div class="browse">
  {#if failed}<p class="dim" role="alert">{failed}</p>{/if}
  {#if kind === "queue"}
    <h2>{LABEL.queue}</h2>
    <TrackMenu class="holo-scroll" find={queueEntry}>
      <ol class="rows">
        {#each queue.items as item, i (i + item.path)}
          <li data-queue-index={i}>
            <button class="row" class:current={i === queue.index} aria-current={i === queue.index ? "true" : undefined} onclick={() => player({ type: "jump", index: i })}>
              <Cover path={item.cover} size={36} seed={coverSeed(item)} title={item.title} />
              <span class="txt"><span class="t ellipsis">{item.title}</span><span class="s ellipsis">{item.artist}</span></span>
              <span class="s">{formatTime(item.duration)}</span>
            </button>
          </li>
        {:else}
          <li class="dim">La file est vide.</li>
        {/each}
      </ol>
    </TrackMenu>
  {:else if grouped && !picked}
    <h2>{LABEL[kind]}</h2>
    <TrackMenu class="holo-scroll" find={findCard}>
      <ul class="rows">
        {#each entries as e, i (i + e.label)}
          <li data-card={i}>
            <button class="row" onclick={() => open(e)}>
              <Cover path={e.cover} size={36} seed={kind === "albums" ? coverSeed({ title: "", artist: e.sub, album: e.label }) : e.label} title={e.label} />
              <span class="txt"><span class="t ellipsis">{e.label}</span><span class="s ellipsis">{e.sub}</span></span>
            </button>
          </li>
        {:else}
          <li class="dim">Rien pour l'instant.</li>
        {/each}
      </ul>
    </TrackMenu>
  {:else}
    <div class="head">
      {#if picked}
        <IconButton label="Retour à la liste" onclick={() => (picked = null)}><ArrowLeft size={18} /></IconButton>
        <div class="txt"><h2 class="ellipsis">{picked.label}</h2><span class="s ellipsis">{picked.sub}</span></div>
        <Button variant="primary" onclick={() => playAll(false)}><Play size={14} /> Tout lire</Button>
        <Button variant="ghost" onclick={() => playAll(true)}><Shuffle size={14} /> Aléatoire</Button>
      {:else}
        <h2>{LABEL[kind]}</h2>
        {#if kind === "library"}<input type="search" bind:value={query} placeholder="Rechercher" aria-label="Rechercher dans la bibliothèque" />{/if}
      {/if}
    </div>
    <div class="list"><TrackList {tracks} label={picked?.label ?? LABEL[kind]} /></div>
  {/if}
</div>

<style>
  .browse { flex: 1; min-width: 0; min-height: 0; display: flex; flex-direction: column; gap: var(--space-2); padding: var(--space-3) var(--space-3) 0; }
  h2 { margin: 0; font-size: calc(var(--font-size-base) * 16 / 14); font-weight: 600; }
  .head { display: flex; align-items: center; flex-wrap: wrap; gap: var(--space-2); min-height: var(--hit); }
  .head .txt { flex: 1 1 8em; }
  .head input { flex: 1; min-width: 0; }
  .browse :global(.holo-scroll) { flex: 1; min-height: 0; overflow: auto; }
  .list { flex: 1; min-height: 0; }
  .rows { list-style: none; margin: 0; padding: 0 0 var(--space-2); display: flex; flex-direction: column; gap: 2px; }
  .row {
    width: 100%;
    display: flex;
    align-items: center;
    gap: var(--space-3);
    padding: var(--space-1) var(--space-3) var(--space-1) var(--space-1);
    border: 0;
    border-radius: var(--radius-m);
    background: transparent;
    color: inherit;
    font: inherit;
    text-align: left;
    cursor: pointer;
    transition: background-color var(--dur-fast) ease-out;
  }
  .row:hover { background: var(--surface-2); }
  .row.current .t { color: var(--on-glass-accent); }
  .txt { flex: 1; min-width: 0; display: flex; flex-direction: column; }
  .t { font-weight: 600; }
  .s { color: var(--c-text-dim); font-size: calc(var(--font-size-base) * 12 / 14); }
</style>
