<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { Play, RefreshCw, Volume2, Volume1, VolumeX } from "@lucide/svelte";
  import IconButton from "./ui/IconButton.svelte";
  import Button from "./ui/Button.svelte";
  import Slider from "./ui/Slider.svelte";
  import Select from "./ui/Select.svelte";
  import Cover from "./Cover.svelte";
  import { coverSeed } from "./genCover";
  import { getSetting, player } from "./api";
  import { ps, playItems } from "./player.svelte";
  import { lib, libState, playFrom, toItem, type Album, type Stats, type Track } from "./library.svelte";
  import { formatDuration } from "./format";
  import { toast } from "./toast.svelte";

  // The small panels afloat around the central frame of the Futuriste immersive mode. They show
  // what the library and the player already know, and send the messages the settings send.
  let {
    added,
    albums,
    onopen,
    onaudio,
  }: {
    /** The tracks added last, the most recent first. */
    added: Track[];
    albums: Album[];
    /** Opens an album in the central frame. */
    onopen: (album: Album) => void;
    /** Leaves for the audio settings (the full equalizer). */
    onaudio: () => void;
  } = $props();

  const stateLabel = { playing: "En lecture", paused: "En pause", stopped: "À l'arrêt" } as const;

  // ---- from the library: what was added last, what was played most this week
  let stats = $state<Stats | null>(null);
  $effect(() => {
    void libState.version;
    lib.stats("week").then((s) => (stats = s)).catch(() => (stats = null));
  });
  const newest = $derived(added[0]);
  const top = $derived(stats?.topTracks[0]?.[0]);

  // ---- an album of the library to hear again, drawn at random until the user asks for another
  let pick = $state(0);
  const withCover = $derived(albums.filter((a) => a.cover));
  const pool = $derived(withCover.length ? withCover : albums);
  const album = $derived(pool.length ? pool[pick % pool.length] : null);
  $effect(() => {
    if (pool.length) pick = Math.floor(Math.random() * pool.length);
  });
  async function playAlbum(a: Album) {
    try {
      const tracks = (await lib.tracks({ album: a.album, albumArtist: a.artist })).filter((t) => !t.missing);
      if (tracks.length) playItems(tracks.map(toItem));
      else toast("Les fichiers de cet album sont introuvables sur le disque.", "error");
    } catch (e) {
      toast(String(e), "error");
    }
  }

  // ---- sound: the same volume, equalizer and output as the player bar and the audio settings
  type Eq = { enabled: boolean; preamp: number; bass: number; treble: number; bands: { freq: number; gain: number; q: number }[] };
  let eq = $state<Eq | null>(null);
  let devices = $state<string[]>([]);
  let defaultDevice = $state<string | null>(null);
  let device = $state("");
  (async () => {
    try {
      const saved = await getSetting("audio.eq");
      if (saved) eq = JSON.parse(saved);
      device = (await getSetting("audio.device")) ?? "";
      const d = await invoke<{ devices: string[]; default: string | null }>("audio_devices");
      devices = d.devices;
      defaultDevice = d.default;
    } catch {
      /* the panel then only offers the volume and the way to the settings */
    }
  })();
  function toggleEq() {
    if (!eq) return;
    eq.enabled = !eq.enabled;
    player({ type: "eq", settings: $state.snapshot(eq) });
  }
  function setDevice(name: string) {
    device = name;
    player({ type: "device", name: name || null });
  }
</script>

<div class="panels">
  {#if newest || top}
    <section class="panel tl" aria-label="De votre bibliothèque">
      <h2>De votre bibliothèque</h2>
      {#if newest}
        <button class="line" onclick={() => playFrom(added, newest)} title="Lire {newest.title}">
          <Cover path={newest.cover} size={36} seed={coverSeed(newest)} title={newest.title} />
          <span class="names"><span class="k">Ajouté récemment</span><span class="t ellipsis">{newest.title}</span><span class="s ellipsis">{newest.artist}</span></span>
        </button>
      {/if}
      {#if top}
        <button class="line" onclick={() => playItems([toItem(top)])} title="Lire {top.title}">
          <Cover path={top.cover} size={36} seed={coverSeed(top)} title={top.title} />
          <span class="names"><span class="k">Le plus écouté cette semaine</span><span class="t ellipsis">{top.title}</span><span class="s ellipsis">{top.artist}</span></span>
        </button>
      {/if}
    </section>
  {/if}

  <section class="panel tr" aria-label="Son">
    <h2>Son</h2>
    <div class="row">
      <IconButton size="s" label={ps.muted ? "Réactiver le son" : "Couper le son"} onclick={() => player({ type: "mute", muted: !ps.muted })}>
        {#if ps.muted || ps.volume === 0}<VolumeX size={16} />{:else if ps.volume < 0.5}<Volume1 size={16} />{:else}<Volume2 size={16} />{/if}
      </IconButton>
      <Slider label="Volume" value={ps.volume} valueText="{Math.round(ps.volume * 100)} %" oninput={(v) => { ps.volume = v; player({ type: "volume", value: v }); }} />
    </div>
    <div class="row">
      <span class="k grow">Égaliseur</span>
      {#if eq}<button class="chip" aria-pressed={eq.enabled} onclick={toggleEq}>{eq.enabled ? "Activé" : "Désactivé"}</button>{/if}
      <Button variant="ghost" onclick={onaudio}>Régler</Button>
    </div>
    <div class="row">
      <Select label="Sortie audio" value={device} options={[{ value: "", label: `Par défaut${defaultDevice ? ` (${defaultDevice})` : ""}` }, ...devices.map((d) => ({ value: d, label: d }))]} onchange={setDevice} />
    </div>
  </section>

  {#if album}
    <section class="panel mr" aria-label="À redécouvrir">
      <div class="head">
        <h2>À redécouvrir</h2>
        {#if pool.length > 1}<IconButton size="s" label="Un autre album" onclick={() => (pick = (pick + 1 + Math.floor(Math.random() * (pool.length - 1))) % pool.length)}><RefreshCw size={14} /></IconButton>{/if}
      </div>
      <div class="found">
        <Cover path={album.cover} size={72} seed={coverSeed({ title: "", artist: album.artist, album: album.album })} title={album.album} />
        <div class="names">
          <span class="t ellipsis" title={album.album}>{album.album}</span>
          <span class="s ellipsis">{album.artist}</span>
          <span class="s">{[album.year, `${album.tracks} titre${album.tracks > 1 ? "s" : ""}`, formatDuration(album.duration)].filter(Boolean).join(" · ")}</span>
        </div>
      </div>
      <div class="row">
        <Button variant="primary" onclick={() => playAlbum(album)}><Play size={14} /> Lire</Button>
        <Button variant="ghost" onclick={() => onopen(album)}>Voir les titres</Button>
      </div>
    </section>
  {/if}

  {#if ps.current}
    <section class="panel br" aria-label="En cours">
      <Cover path={ps.current.cover} size={44} seed={coverSeed(ps.current)} title={ps.current.title} />
      <div class="names"><span class="t ellipsis">{ps.current.title}</span><span class="s ellipsis">{ps.current.artist}</span></div>
      <span class="state" role="status">{stateLabel[ps.status]}</span>
    </section>
  {/if}
</div>

<style>
  /* Only where the frame leaves room at its sides: a narrower window keeps the frame and the galleries. */
  .panels { display: none; }
  @media (min-width: 1180px) and (min-height: 640px) {
    .panels { display: contents; }
  }
  .panel {
    position: absolute;
    z-index: 3;
    width: var(--holo-panel);
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    padding: var(--space-3);
    border: 1px solid var(--holo-line);
    border-radius: var(--holo-card-radius);
    background: var(--holo-glass);
    box-shadow: var(--holo-card-shadow);
    color: var(--c-text);
  }
  .tl { left: var(--space-5); top: var(--space-5); transform: perspective(var(--holo-depth)) rotateY(14deg); transform-origin: 0 50%; }
  .tr { right: var(--space-5); top: var(--space-5); transform: perspective(var(--holo-depth)) rotateY(-14deg); transform-origin: 100% 50%; border-color: color-mix(in srgb, var(--holo-b) 60%, transparent); }
  .mr { right: var(--space-5); top: 65%; transform: perspective(var(--holo-depth)) rotateY(-14deg); transform-origin: 100% 50%; }
  .br { right: calc(var(--space-5) * 2); bottom: var(--space-4); flex-direction: row; align-items: center; gap: var(--space-3); transform: perspective(var(--holo-depth)) rotateY(-12deg) rotateX(6deg); transform-origin: 100% 50%; }
  h2 { margin: 0; font-size: calc(var(--font-size-base) * 12 / 14); font-weight: 600; letter-spacing: 0.08em; text-transform: uppercase; color: var(--c-text-dim); }
  .head { display: flex; align-items: center; justify-content: space-between; }
  .row { display: flex; align-items: center; gap: var(--space-2); }
  .row :global(.sel) { flex: 1; min-width: 0; }
  .grow { flex: 1; }
  .line { display: flex; align-items: center; gap: var(--space-3); padding: var(--space-1); border: 0; border-radius: var(--radius-m); background: transparent; color: inherit; font: inherit; text-align: left; cursor: pointer; transition: background-color var(--dur-fast) ease-out; }
  .line:hover { background: var(--surface-2); }
  .found { display: flex; align-items: center; gap: var(--space-3); }
  .names { flex: 1; min-width: 0; display: flex; flex-direction: column; }
  .k { color: var(--c-text-dim); font-size: calc(var(--font-size-base) * 12 / 14); }
  .t { font-weight: 600; }
  .s { color: var(--c-text-dim); font-size: calc(var(--font-size-base) * 12 / 14); }
  .state { flex: none; color: var(--holo-a); font-size: calc(var(--font-size-base) * 12 / 14); }
  .chip { min-height: 28px; padding: 0 var(--space-3); border: 1px solid var(--holo-line); border-radius: var(--radius-pill); background: transparent; color: var(--c-text); font: inherit; cursor: pointer; }
  .chip[aria-pressed="true"] { border-color: var(--holo-a); background: color-mix(in srgb, var(--holo-a) 16%, transparent); }
</style>
