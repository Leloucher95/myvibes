<script lang="ts">
  import { open } from "@tauri-apps/plugin-dialog";
  import { FolderOpen } from "@lucide/svelte";
  import Button from "../ui/Button.svelte";
  import Cover from "../Cover.svelte";
  import { playItems } from "../player.svelte";
  import { lib, libState, toItem, type Play, type Stats, type Track } from "../library.svelte";
  import { formatDuration } from "../format";
  import type { QueueItem } from "../api";

  const AUDIO = ["mp3", "flac", "wav", "m4a", "aac", "ogg", "opus", "webm", "aiff", "aif"];

  let recent = $state<Play[]>([]);
  let added = $state<Track[]>([]);
  let stats = $state<Stats | null>(null);

  $effect(() => {
    void libState.version;
    lib.history(30).then((h) => {
      // Keep the most recent play of each track.
      const seen = new Set<number>();
      recent = h.filter((p) => !seen.has(p.track.id) && seen.add(p.track.id)).slice(0, 12);
    });
    lib.tracks().then((t) => (added = [...t].sort((a, b) => b.addedAt - a.addedAt).slice(0, 12)));
    lib.stats("week").then((s) => (stats = s));
  });

  async function openFiles() {
    const picked = await open({ multiple: true, filters: [{ name: "Audio", extensions: AUDIO }] });
    if (!picked) return;
    const paths = Array.isArray(picked) ? picked : [picked];
    const items: QueueItem[] = paths.map((p) => ({
      trackId: null,
      path: p,
      title: p.split(/[\\/]/).pop()!.replace(/\.[^.]+$/, ""),
      artist: "",
      album: "",
      duration: 0,
      cover: null,
    }));
    playItems(items);
  }
</script>

<section>
  <header>
    <h1>Accueil</h1>
    <Button onclick={openFiles}><FolderOpen size={16} /> Ouvrir des fichiers</Button>
  </header>

  {#if stats}
    <div class="stats" aria-label="Cette semaine">
      <div><b>{stats.plays}</b><span class="dim">écoutes cette semaine</span></div>
      <div><b>{formatDuration(stats.listened)}</b><span class="dim">d'écoute</span></div>
      <div><b>{stats.libraryTracks}</b><span class="dim">titres dans la bibliothèque</span></div>
      <div><b>{stats.topArtists[0]?.[0] ?? "—"}</b><span class="dim">artiste de la semaine</span></div>
    </div>
  {/if}

  {#each [{ title: "Écoutés récemment", list: recent.map((p) => p.track) }, { title: "Ajoutés récemment", list: added }] as shelf (shelf.title)}
    {#if shelf.list.length}
      <h2>{shelf.title}</h2>
      <ul class="shelf">
        {#each shelf.list as t, i (t.id)}
          <li>
            <button class="card" onclick={() => playItems(shelf.list.filter((x) => !x.missing).map(toItem), i)} title="{t.title} — {t.artist}">
              <Cover path={t.cover} size={140} />
              <span class="ct ellipsis">{t.title}</span>
              <span class="cs ellipsis dim">{t.artist}</span>
            </button>
          </li>
        {/each}
      </ul>
    {/if}
  {/each}
</section>

<style>
  section { display: flex; flex-direction: column; gap: var(--space-4); }
  header { display: flex; align-items: center; justify-content: space-between; }
  h1 { font-size: 28px; }
  h2 { font-size: 18px; }
  .stats { display: grid; grid-template-columns: repeat(auto-fit, minmax(160px, 1fr)); gap: var(--space-3); }
  .stats div { display: flex; flex-direction: column; gap: 2px; padding: var(--space-3) var(--space-4); background: var(--surface-2); border-radius: var(--radius-m); }
  .stats b { font-size: 20px; font-family: var(--font-display); }
  .stats span { font-size: 12px; }
  .shelf { list-style: none; margin: 0; padding: 0 0 var(--space-2); display: grid; grid-auto-flow: column; grid-auto-columns: 156px; gap: var(--space-3); overflow-x: auto; }
  .card { width: 100%; display: flex; flex-direction: column; gap: 2px; border: 0; background: transparent; text-align: left; padding: var(--space-2); border-radius: var(--radius-m); cursor: pointer; }
  .card:hover { background: var(--surface-2); }
  .ct { font-weight: 600; margin-top: var(--space-1); }
  .cs { font-size: 12px; }
</style>
