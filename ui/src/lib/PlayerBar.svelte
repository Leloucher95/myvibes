<script lang="ts">
  import { Heart, Play, Pause, SkipBack, SkipForward, Shuffle, Repeat, Repeat1, Volume2, Volume1, VolumeX, ListMusic, PictureInPicture2, MicVocal, Maximize2 } from "@lucide/svelte";
  import IconButton from "./ui/IconButton.svelte";
  import Slider from "./ui/Slider.svelte";
  import SeekBar from "./SeekBar.svelte";
  import { openImmersive } from "./immersive.svelte";
  import Cover from "./Cover.svelte";
  import { player } from "./api";
  import { ps } from "./player.svelte";
  import { ui } from "./uiState.svelte";
  import { frosted } from "./frost.svelte";
  import { shownLook } from "./appearance.svelte";
  import { lib, libState } from "./library.svelte";
  import { toast } from "./toast.svelte";

  const hasTrack = $derived(ps.current !== null);
  const variant = $derived(shownLook().player);
  const nextRepeat = { off: "all", all: "one", one: "off" } as const;
  const repeatLabel = { off: "Répétition désactivée", all: "Répéter la file", one: "Répéter le morceau" } as const;

  // Whether what plays is a favourite, read again from the library whenever one changes: the heart shows what is stored.
  let fav = $state.raw<{ id: number; on: boolean } | null>(null);
  const liked = $derived(fav && fav.id === ps.current?.trackId ? fav.on : null);
  $effect(() => {
    const id = ps.current?.trackId ?? null;
    void libState.favorites;
    if (id !== null) lib.track(id).then((t) => (fav = t && { id: t.id, on: t.favorite })).catch(() => (fav = null));
  });

  async function toggleLiked() {
    if (!fav || liked === null) return;
    try {
      await lib.setFavorite(fav.id, !liked);
      libState.version++; // the lists on screen show their hearts again
    } catch (err) {
      toast(String(err), "error");
    }
  }
</script>

<footer class="bar" aria-label="Lecteur" use:frosted={variant !== "bar"}>
  <div class="now">
    {#if ps.current}
      <Cover path={ps.current.cover} size={variant === "pill" ? 40 : 56} alt="" />
      <div class="meta">
        <div class="title ellipsis" title={ps.current.title}>{ps.current.title}</div>
        <div class="artist dim ellipsis">{ps.current.artist}</div>
      </div>
      <IconButton label={liked ? "Retirer des favoris" : "Ajouter aux favoris"} active={liked === true} aria-pressed={liked === true} disabled={liked === null} onclick={toggleLiked}>
        <Heart size={16} fill={liked ? "currentColor" : "none"} />
      </IconButton>
    {:else}
      <div class="meta dim">Aucune lecture en cours</div>
    {/if}
  </div>

  <div class="center">
    <div class="buttons">
      <IconButton label={ps.shuffle ? "Désactiver la lecture aléatoire" : "Lecture aléatoire"} active={ps.shuffle} onclick={() => player({ type: "shuffle", on: !ps.shuffle })}>
        <Shuffle size={16} />
      </IconButton>
      <IconButton label="Précédent" disabled={!hasTrack} onclick={() => player({ type: "prev" })}><SkipBack size={18} /></IconButton>
      <IconButton size="l" label={ps.status === "playing" ? "Pause" : "Lecture"} disabled={!hasTrack} onclick={() => player({ type: "toggle" })}>
        {#if ps.status === "playing"}<Pause size={22} />{:else}<Play size={22} />{/if}
      </IconButton>
      <IconButton label="Suivant" disabled={!hasTrack} onclick={() => player({ type: "next" })}><SkipForward size={18} /></IconButton>
      <IconButton label={repeatLabel[ps.repeat]} active={ps.repeat !== "off"} onclick={() => player({ type: "repeat", mode: nextRepeat[ps.repeat] })}>
        {#if ps.repeat === "one"}<Repeat1 size={16} />{:else}<Repeat size={16} />{/if}
      </IconButton>
    </div>
    <div class="seek"><SeekBar /></div>
  </div>

  <div class="right">
    {#if !ps.deviceOk}<span class="warn" role="status">Aucune sortie audio</span>{/if}
    <IconButton label="Paroles" active={ui.lyricsOpen && !ui.queueOpen} onclick={() => { ui.lyricsOpen = !(ui.lyricsOpen && !ui.queueOpen); ui.queueOpen = false; }}><MicVocal size={18} /></IconButton>
    <IconButton label="File d'attente" active={ui.queueOpen} onclick={() => { ui.queueOpen = !ui.queueOpen; if (ui.queueOpen) ui.lyricsOpen = false; }}><ListMusic size={18} /></IconButton>
    <IconButton label="Mini-lecteur" onclick={() => ui.openMini()}><PictureInPicture2 size={18} /></IconButton>
    <IconButton label="Mode immersif (F11)" onclick={openImmersive}><Maximize2 size={18} /></IconButton>
    <IconButton label={ps.muted ? "Réactiver le son" : "Couper le son"} onclick={() => player({ type: "mute", muted: !ps.muted })}>
      {#if ps.muted || ps.volume === 0}<VolumeX size={18} />{:else if ps.volume < 0.5}<Volume1 size={18} />{:else}<Volume2 size={18} />{/if}
    </IconButton>
    <div class="volume">
      <Slider label="Volume" value={ps.volume} valueText="{Math.round(ps.volume * 100)} %" oninput={(v) => { ps.volume = v; player({ type: "volume", value: v }); }} />
    </div>
  </div>
</footer>

<style>
  .bar {
    height: var(--playerbar-h);
    display: grid;
    grid-template-columns: minmax(180px, 1fr) minmax(320px, 2fr) minmax(180px, 1fr);
    align-items: center;
    gap: var(--space-4);
    padding: 0 var(--space-4);
    flex: none;
  }
  /* Universes (look.player): a floating rounded bar, or a hi-fi faceplate. */
  :global(html[data-player="floating"]) .bar {
    margin: 0 var(--space-3) var(--space-3);
    border-radius: var(--radius-l);
    background-color: var(--surface);
    background-image: var(--panel-overlay);
    box-shadow: var(--shadow), var(--edge);
  }
  /* A capsule: transport on the left, the track and a thin progress line in the middle, tools on the right. */
  :global(html[data-player="pill"]) .bar {
    align-self: center;
    width: min(calc(var(--font-size-base) * 58), calc(100% - var(--space-5) * 2));
    height: max(calc(var(--hit) * 2), calc(var(--font-size-base) * var(--line-height) * 2 + var(--space-5)));
    margin: 0 0 var(--space-3);
    grid-template-columns: auto minmax(0, 1fr) auto;
    gap: var(--space-3);
    padding: 0 var(--space-3);
    border-radius: var(--radius-pill);
    background-color: var(--surface);
    background-image: var(--panel-overlay);
    box-shadow: var(--shadow), var(--edge);
  }
  :global(html[data-player="pill"]) .center { display: contents; }
  :global(html[data-player="pill"]) .buttons { grid-area: 1 / 1; gap: 0; }
  :global(html[data-player="pill"]) .now { grid-area: 1 / 2; padding-bottom: var(--space-2); }
  :global(html[data-player="pill"]) .seek { grid-area: 1 / 2; align-self: end; max-width: none; }
  :global(html[data-player="pill"]) .seek :global(.time) { display: none; }
  :global(html[data-player="pill"]) .right { grid-area: 1 / 3; }
  :global(html[data-player="pill"]) .volume { width: calc(var(--font-size-base) * 5); }
  :global(html[data-player="deck"]) .bar {
    border-top: 2px solid var(--c-border);
    background-color: var(--surface-2);
    background-image: var(--panel-overlay);
    box-shadow: var(--edge);
  }
  .now { display: flex; align-items: center; gap: var(--space-3); min-width: 0; }
  .meta { min-width: 0; }
  .title { font-weight: 600; }
  .artist { font-size: calc(var(--font-size-base) * 12 / 14); }
  .center { display: flex; flex-direction: column; align-items: center; gap: var(--space-1); }
  .buttons { display: flex; align-items: center; gap: var(--space-2); }
  .seek { display: flex; align-items: center; gap: var(--space-3); width: 100%; max-width: 640px; --slider-fill: var(--seek-fill); }
  .right { display: flex; align-items: center; justify-content: flex-end; gap: var(--space-1); }
  .volume { width: 110px; }
  .warn { color: var(--on-glass-warning); font-size: calc(var(--font-size-base) * 12 / 14); margin-right: var(--space-2); }
</style>
