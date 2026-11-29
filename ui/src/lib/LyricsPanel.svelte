<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { untrack } from "svelte";
  import { X } from "@lucide/svelte";
  import IconButton from "./ui/IconButton.svelte";
  import Button from "./ui/Button.svelte";
  import { player, getSetting, setSetting } from "./api";
  import { ps } from "./player.svelte";
  import { ui } from "./uiState.svelte";

  interface Lyrics { synced: [number, string][]; plain: string | null; source: string }

  let lyrics = $state<Lyrics | null>(null);
  let loading = $state(false);
  let error = $state("");
  let online = $state(false);
  let list: HTMLOListElement | undefined = $state();

  getSetting("lyrics.online").then((v) => (online = v === "1"));

  async function load(allowOnline: boolean) {
    const c = ps.current;
    lyrics = null;
    error = "";
    if (!c) return;
    loading = true;
    try {
      lyrics = await invoke<Lyrics | null>("lyrics_get", {
        path: c.path, artist: c.artist, title: c.title, album: c.album, duration: ps.duration || c.duration, onlineOk: allowOnline,
      });
    } catch (e) {
      error = String(e);
    } finally {
      loading = false;
    }
  }

  // Reload when the track changes (path identifies it), never on position updates.
  const key = $derived(ps.current?.path ?? "");
  // load() reads ps (re-emitted every 250 ms while playing): untracked, or the panel would
  // reload and blink on every position update.
  $effect(() => {
    void key;
    void online;
    untrack(() => load(online));
  });

  async function enableOnline() {
    await setSetting("lyrics.online", "1");
    online = true;
  }

  // Lines light up slightly early so they read in time with the voice.
  const LEAD = 0.15;
  const active = $derived.by(() => {
    const s = lyrics?.synced ?? [];
    let i = -1;
    for (let k = 0; k < s.length && s[k][0] <= ps.position + LEAD; k++) i = k;
    return i;
  });

  $effect(() => {
    if (active < 0 || !list) return;
    list.children[active]?.scrollIntoView({ block: "center", behavior: "smooth" });
  });
</script>

<aside class="lyrics" aria-label="Paroles">
  <header>
    <h2>Paroles</h2>
    <IconButton label="Fermer les paroles" onclick={() => (ui.lyricsOpen = false)}><X size={16} /></IconButton>
  </header>
  {#if !ps.current}
    <p class="dim pad">Aucune lecture en cours.</p>
  {:else if loading}
    <p class="dim pad" role="status">Recherche des paroles…</p>
  {:else if error}
    <p class="err pad" role="alert">{error}</p>
  {:else if lyrics && lyrics.synced.length}
    <ol bind:this={list}>
      {#each lyrics.synced as [t, line], i (i)}
        <li>
          <button class:on={i === active} class:past={i < active} onclick={() => player({ type: "seek", secs: t })}>{line || "♪"}</button>
        </li>
      {/each}
    </ol>
    <p class="dim small pad">Source : {lyrics.source}. Cliquez une ligne pour y aller.</p>
  {:else if lyrics?.plain}
    <p class="plain pad">{lyrics.plain}</p>
    <p class="dim small pad">Source : {lyrics.source} (non synchronisées).</p>
  {:else}
    <div class="pad empty">
      <p class="dim">Pas de paroles dans le fichier ni de fichier .lrc à côté.</p>
      {#if !online}
        <p class="dim small">LRCLIB est une base de paroles libre et gratuite. Seuls l'artiste, le titre, l'album et la durée lui sont envoyés.</p>
        <Button onclick={enableOnline}>Chercher en ligne sur LRCLIB</Button>
      {:else}
        <p class="dim small">Rien trouvé sur LRCLIB non plus.</p>
        <button class="link" onclick={async () => { online = false; await setSetting("lyrics.online", "0"); }}>Ne plus chercher en ligne</button>
      {/if}
    </div>
  {/if}
</aside>

<style>
  .lyrics {
    width: 340px;
    flex: none;
    display: flex;
    flex-direction: column;
    background: var(--surface);
    border-top-left-radius: var(--radius-l);
    margin-left: var(--space-2);
    min-height: 0;
    backdrop-filter: blur(var(--blur));
  }
  header { display: flex; align-items: center; justify-content: space-between; padding: var(--space-4) var(--space-4) var(--space-2); }
  h2 { font-size: 16px; }
  .pad { padding: 0 var(--space-4); }
  .empty { display: flex; flex-direction: column; gap: var(--space-2); align-items: flex-start; }
  .empty p { margin: 0; }
  .small { font-size: 12px; }
  .err { color: var(--c-danger); }
  ol { list-style: none; margin: 0; padding: var(--space-2) var(--space-3) 40%; overflow: auto; flex: 1; }
  ol button {
    display: block;
    width: 100%;
    text-align: left;
    border: 0;
    background: none;
    padding: var(--space-2);
    border-radius: var(--radius-s);
    font: inherit;
    font-size: 17px;
    font-weight: 600;
    line-height: 1.35;
    color: var(--c-text-dim);
    cursor: pointer;
    transition: color var(--dur-med) ease-out, transform var(--dur-med) ease-out;
    transform-origin: left center;
  }
  ol button:hover { background: var(--surface-2); }
  ol button.past { opacity: 0.6; }
  ol button.on { color: var(--c-text); transform: scale(1.04); }
  .plain { white-space: pre-line; overflow: auto; flex: 1; line-height: 1.5; }
  .link { border: 0; background: none; color: var(--c-accent); cursor: pointer; padding: 0; text-decoration: underline; font: inherit; font-size: 12px; }
</style>
