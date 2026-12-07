<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { untrack } from "svelte";
  import { SlidersHorizontal, X } from "@lucide/svelte";
  import Button from "./ui/Button.svelte";
  import IconButton from "./ui/IconButton.svelte";
  import Help from "./ui/Help.svelte";
  import Modal from "./ui/Modal.svelte";
  import { player, getSetting, setSetting } from "./api";
  import { ps } from "./player.svelte";
  import { formatTime } from "./format";
  import { activeLine, offsetKey } from "./lyricsOffset";

  type Size = "s" | "m" | "l";
  /** `source: false` (immersive mode): the line that names the source is never shown. */
  let { size: initialSize = "m", source = true }: { size?: Size; source?: boolean } = $props();

  interface Lyrics { synced: [number, string][]; plain: string | null; source: string; confidence: number | null; lrclibId: number | null }
  interface Candidate { id: number; trackName: string; artistName: string; albumName: string; duration: number; synced: boolean; score: number }

  let lyrics = $state<Lyrics | null>(null);
  let loading = $state(false);
  let error = $state("");
  let online = $state(false);
  let list: HTMLOListElement | undefined = $state();
  let offset = $state(0);
  let size = $state<Size>(untrack(() => initialSize));
  let toolsOpen = $state(false); // offset and text size: rarely needed, kept out of the way
  let pickOpen = $state(false);
  let candidates = $state<Candidate[] | null>(null);
  let pickError = $state("");
  let pickFor: ReturnType<typeof track> = null;

  let srcHidden = $state(false);
  const showSrc = $derived(source && !srcHidden);
  getSetting("lyrics.source.hidden").then((v) => (srcHidden = v === "1"));
  async function hideSource(hidden: boolean) {
    srcHidden = hidden;
    await setSetting("lyrics.source.hidden", hidden ? "1" : "0");
  }

  getSetting("lyrics.online").then((v) => (online = v === "1"));
  getSetting("lyrics.size").then((v) => {
    if (v === "s" || v === "m" || v === "l") size = v;
  });

  const track = () => {
    const c = ps.current;
    // The queue item's duration (from the library), never the decoder's: it is 0 while stopped or
    // without an output device, and the saved choice is keyed on it.
    return c ? { artist: c.artist, title: c.title, album: c.album, path: c.path, duration: c.duration } : null;
  };

  async function load(allowOnline: boolean) {
    const t = track();
    lyrics = null;
    error = "";
    offset = 0;
    if (!t) return;
    offset = Number((await getSetting(offsetKey(t.artist, t.title))) ?? 0) || 0;
    loading = true;
    try {
      lyrics = await invoke<Lyrics | null>("lyrics_get", { ...t, onlineOk: allowOnline });
    } catch (e) {
      error = String(e);
    } finally {
      loading = false;
    }
  }

  // Reload when the track changes (path identifies it), never on position updates.
  const key = $derived(ps.current?.path ?? "");
  // load() reads ps (re-emitted every 250 ms while playing): untracked, or it would reload and blink.
  $effect(() => {
    void key;
    void online;
    untrack(() => load(online));
  });

  async function enableOnline() {
    await setSetting("lyrics.online", "1");
    online = true;
  }

  async function shift(by: number | null) {
    const t = track();
    if (!t) return;
    offset = by === null ? 0 : Math.max(-10, Math.min(10, Math.round((offset + by) * 10) / 10));
    await setSetting(offsetKey(t.artist, t.title), String(offset));
  }

  async function cycleSize(dir: 1 | -1) {
    const order: Size[] = ["s", "m", "l"];
    size = order[Math.max(0, Math.min(2, order.indexOf(size) + dir))];
    await setSetting("lyrics.size", size);
  }

  async function openPicker() {
    const t = track();
    if (!t) return;
    pickFor = t;
    pickOpen = true;
    candidates = null;
    pickError = "";
    try {
      candidates = await invoke<Candidate[]>("lyrics_candidates", { artist: t.artist, title: t.title, duration: t.duration });
    } catch (e) {
      pickError = String(e);
    }
  }

  /** Saved for the track the picker was opened for, even if another one plays by now. */
  async function choose(id: number | null) {
    const t = pickFor;
    if (!t) return;
    pickOpen = false;
    try {
      const l = await invoke<Lyrics | null>("lyrics_choose", { artist: t.artist, title: t.title, duration: t.duration, id });
      if (ps.current?.path === t.path) lyrics = l;
    } catch (e) {
      error = String(e);
    }
  }

  const times = $derived((lyrics?.synced ?? []).map(([t]) => t));
  const active = $derived(activeLine(times, ps.position, offset));

  $effect(() => {
    if (active < 0 || !list) return;
    list.children[active]?.scrollIntoView({ block: "center", behavior: "smooth" });
  });

  const pct = (n: number) => `${Math.round(n * 100)} %`;
  const fmtOffset = (n: number) => `${n > 0 ? "+" : ""}${n.toLocaleString("fr-FR", { minimumFractionDigits: 1, maximumFractionDigits: 1 })} s`;
</script>

<div class="view size-{size}">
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
          <button class:on={i === active} class:past={i < active} onclick={() => player({ type: "seek", secs: Math.max(0, t + offset) })}>{line || "♪"}</button>
        </li>
      {/each}
    </ol>
  {:else if lyrics?.plain}
    <p class="plain pad">{lyrics.plain}</p>
  {:else}
    <div class="pad empty">
      <p class="dim">Pas de paroles dans le fichier ni de fichier .lrc à côté.</p>
      {#if !online}
        <p class="dim small">LRCLIB est une base de paroles libre et gratuite. Seuls l'artiste, le titre, l'album et la durée lui sont envoyés.</p>
        <Button onclick={enableOnline}>Chercher en ligne sur LRCLIB</Button>
      {:else}
        <p class="dim small">Rien trouvé automatiquement sur LRCLIB.</p>
        <Button onclick={openPicker}>Chercher parmi les résultats</Button>
        <button class="link" onclick={async () => { online = false; await setSetting("lyrics.online", "0"); }}>Ne plus chercher en ligne</button>
      {/if}
    </div>
  {/if}

  {#if ps.current && lyrics}
    <footer class="pad" class:bare={!showSrc}>
      <div class="src">
        {#if showSrc}<p class="dim small">
          Source : {lyrics.source}{lyrics.confidence !== null && lyrics.confidence < 1 ? ` · correspondance ${pct(lyrics.confidence)}` : ""}{lyrics.synced.length ? "" : " (non synchronisées)"}.
          {#if online}<button class="link" onclick={openPicker}>Pas les bonnes paroles ?</button>{/if}
        </p>{/if}
        <span class="acts">
        {#if showSrc}<IconButton label="Masquer la source des paroles" size="s" onclick={() => hideSource(true)}><X size={14} /></IconButton>{/if}
        <IconButton label="Réglages des paroles (décalage, taille du texte)" size="s" active={toolsOpen} aria-expanded={toolsOpen} aria-controls="lyrics-tools" onclick={() => (toolsOpen = !toolsOpen)}><SlidersHorizontal size={14} /></IconButton>
        </span>
      </div>
      <div class="tools" id="lyrics-tools" role="group" aria-label="Réglages des paroles" hidden={!toolsOpen}>
        {#if lyrics.synced.length}
          <span class="small">Décalage : {fmtOffset(offset)}</span>
          <Help id="lyrics.offset" />
          <Button variant="ghost" onclick={() => shift(-0.1)}>−0,1 s</Button>
          <Button variant="ghost" onclick={() => shift(0.1)}>+0,1 s</Button>
          {#if offset !== 0}<Button variant="ghost" onclick={() => shift(null)}>Réinitialiser</Button>{/if}
        {/if}
        <Button variant="ghost" onclick={() => cycleSize(-1)} disabled={size === "s"}>A−</Button>
        <Button variant="ghost" onclick={() => cycleSize(1)} disabled={size === "l"}>A+</Button>
        <!-- What the hidden line offered stays within reach here. -->
        {#if !showSrc && online}<Button variant="ghost" onclick={openPicker}>Pas les bonnes paroles ?</Button>{/if}
        {#if source && srcHidden}<Button variant="ghost" onclick={() => hideSource(false)}>Afficher la source</Button>{/if}
      </div>
    </footer>
  {/if}
</div>

<Modal bind:open={pickOpen} title="Choisir les paroles" description="La recherche se fait par titre, artiste et album : LRCLIB ne permet pas de chercher par extrait de paroles." width={620}>
  {#if pickError}
    <p class="err">{pickError}</p>
  {:else if !candidates}
    <p class="dim" role="status">Recherche…</p>
  {:else}
    <ul class="cands">
      {#each candidates as c (c.id)}
        <li>
          <button class:current={c.id === lyrics?.lrclibId} onclick={() => choose(c.id)}>
            <span class="ct">{c.trackName} — {c.artistName}</span>
            <span class="dim small">{c.albumName ? `${c.albumName} · ` : ""}{formatTime(c.duration)} · {c.synced ? "synchronisées" : "texte seul"} · correspondance {pct(c.score)}</span>
          </button>
        </li>
      {:else}
        <li class="dim">Aucun résultat sur LRCLIB pour ce titre.</li>
      {/each}
    </ul>
    <div class="row">
      <Button variant="ghost" onclick={() => choose(null)}>Aucune ne correspond</Button>
    </div>
  {/if}
</Modal>

<style>
  .view { display: flex; flex-direction: column; min-height: 0; flex: 1; }
  .pad { padding: 0 var(--space-4); }
  .empty { display: flex; flex-direction: column; gap: var(--space-2); align-items: flex-start; min-height: 0; overflow: auto; }
  .empty p, footer p { margin: 0; }
  .small { font-size: calc(var(--font-size-base) * 12 / 14); }
  .err { color: var(--on-glass-danger); }
  ol { list-style: none; margin: 0; padding: var(--space-2) var(--space-3) var(--lyrics-tail, min(40%, 16em)); overflow: hidden auto; flex: 1; } /* the enlarged current line must not bring a horizontal scrollbar */
  ol button {
    display: block;
    width: 100%;
    text-align: left;
    border: 0;
    background: none;
    padding: var(--space-2);
    border-radius: var(--radius-s);
    font: inherit;
    text-align: var(--lyrics-align, left);
    font-family: var(--font-lyrics, var(--lyrics-font, var(--font-ui)));
    font-size: calc(var(--lyrics-size) * var(--lyrics-scale, 1));
    font-weight: var(--lyrics-weight, 600);
    line-height: var(--lyrics-lh, 1.35);
    color: var(--on-glass-dim);
    cursor: pointer;
    transition: color var(--dur-med) ease-out, transform var(--dur-med) ease-out;
    transform-origin: var(--lyrics-origin, left center);
  }
  .size-s { --lyrics-size: 15px; }
  .size-m { --lyrics-size: 18px; }
  .size-l { --lyrics-size: 24px; }
  ol button:hover { background: var(--surface-2); }
  ol button.past { font-weight: 400; } /* no opacity: the dim colour is already at the AA limit */
  /* The line that is sung: a universe may frame it (tokens/universes.css). */
  ol button.on { color: var(--lyrics-on-ink, var(--c-text)); background: var(--lyrics-on-bg, none); box-shadow: var(--lyrics-on-shadow, none); transform: scale(var(--lyrics-on-scale, 1.04)); opacity: 1; }
  .plain { font-family: var(--font-lyrics, var(--lyrics-font, var(--font-ui))); text-align: var(--lyrics-align, left); white-space: pre-line; overflow: auto; flex: 1; line-height: 1.5; font-size: calc(var(--lyrics-size) * var(--lyrics-scale, 1)); }
  footer { display: flex; flex-direction: column; gap: var(--space-1); padding-top: var(--space-2); padding-bottom: var(--space-3); border-top: 1px solid var(--c-border); }
  .src { display: flex; align-items: center; justify-content: space-between; gap: var(--space-2); }
  .acts { display: flex; align-items: center; gap: var(--space-1); margin-left: auto; }
  footer.bare { border-top: 0; }
  .tools { display: flex; flex-wrap: wrap; align-items: center; gap: var(--space-1); }
  .link { border: 0; background: none; color: var(--on-glass-accent); cursor: pointer; padding: 0; text-decoration: underline; font: inherit; font-size: calc(var(--font-size-base) * 12 / 14); }
  .cands { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: var(--space-1); max-height: 50vh; overflow: auto; }
  .cands button { width: 100%; display: flex; flex-direction: column; gap: 2px; text-align: left; padding: var(--space-2) var(--space-3); border: 1px solid var(--c-border); border-radius: var(--radius-s); background: var(--surface-2); color: var(--c-text); font: inherit; cursor: pointer; }
  .cands button:hover { border-color: var(--c-accent); }
  .cands button.current { border-color: var(--c-accent); box-shadow: 0 0 0 1px var(--c-accent); }
  .ct { font-weight: 600; }
  .row { display: flex; justify-content: flex-end; margin-top: var(--space-3); }
</style>
