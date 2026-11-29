<script lang="ts">
  import { Play, Pause, SkipBack, SkipForward, Shuffle, Repeat, Repeat1, Volume2, Volume1, VolumeX, ListMusic, PictureInPicture2, MicVocal } from "@lucide/svelte";
  import IconButton from "./ui/IconButton.svelte";
  import Slider from "./ui/Slider.svelte";
  import Cover from "./Cover.svelte";
  import { player } from "./api";
  import { ps } from "./player.svelte";
  import { formatTime } from "./format";
  import { ui } from "./uiState.svelte";

  let dragging = $state<number | null>(null);
  // After a seek, the asked position stays shown until Rust reports it (no flash back to the old
  // one); dropped after 2 s if the engine never gets there. Nothing is simulated meanwhile.
  let target = $state<number | null>(null);
  let targetTimer: ReturnType<typeof setTimeout> | undefined;
  $effect(() => {
    if (target !== null && Math.abs(ps.position - target) < 1) target = null;
  });
  const shown = $derived(dragging ?? target ?? ps.position);

  function seek(secs: number) {
    dragging = null;
    target = secs;
    clearTimeout(targetTimer);
    targetTimer = setTimeout(() => (target = null), 2000);
    player({ type: "seek", secs });
  }
  const hasTrack = $derived(ps.current !== null);
  const nextRepeat = { off: "all", all: "one", one: "off" } as const;
  const repeatLabel = { off: "Répétition désactivée", all: "Répéter la file", one: "Répéter le morceau" } as const;
</script>

<footer class="bar" aria-label="Lecteur">
  <div class="now">
    {#if ps.current}
      <Cover path={ps.current.cover} size={56} alt="" />
      <div class="meta">
        <div class="title ellipsis" title={ps.current.title}>{ps.current.title}</div>
        <div class="artist dim ellipsis">{ps.current.artist}</div>
      </div>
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
    <div class="seek">
      <span class="time dim">{formatTime(shown)}</span>
      <Slider
        label="Position dans le morceau"
        value={shown}
        max={Math.max(ps.duration, 0.1)}
        step={0.5}
        disabled={!hasTrack}
        valueText="{formatTime(shown)} sur {formatTime(ps.duration)}"
        oninput={(v) => (dragging = v)}
        oncommit={seek}
      />
      <span class="time dim">{formatTime(ps.duration)}</span>
    </div>
  </div>

  <div class="right">
    {#if !ps.deviceOk}<span class="warn" role="status">Aucune sortie audio</span>{/if}
    <IconButton label="Paroles" active={ui.lyricsOpen && !ui.queueOpen} onclick={() => { ui.lyricsOpen = !(ui.lyricsOpen && !ui.queueOpen); ui.queueOpen = false; }}><MicVocal size={18} /></IconButton>
    <IconButton label="File d'attente" active={ui.queueOpen} onclick={() => { ui.queueOpen = !ui.queueOpen; if (ui.queueOpen) ui.lyricsOpen = false; }}><ListMusic size={18} /></IconButton>
    <IconButton label="Mini-lecteur" onclick={() => ui.openMini()}><PictureInPicture2 size={18} /></IconButton>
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
  .now { display: flex; align-items: center; gap: var(--space-3); min-width: 0; }
  .meta { min-width: 0; }
  .title { font-weight: 600; }
  .artist { font-size: 12px; }
  .center { display: flex; flex-direction: column; align-items: center; gap: var(--space-1); }
  .buttons { display: flex; align-items: center; gap: var(--space-2); }
  .seek { display: flex; align-items: center; gap: var(--space-3); width: 100%; max-width: 640px; }
  .time { font-size: 11px; font-variant-numeric: tabular-nums; min-width: 38px; text-align: center; }
  .right { display: flex; align-items: center; justify-content: flex-end; gap: var(--space-1); }
  .volume { width: 110px; }
  .warn { color: var(--c-warning); font-size: 12px; margin-right: var(--space-2); }
</style>
