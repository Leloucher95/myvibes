<script lang="ts">
  import Slider from "./ui/Slider.svelte";
  import { player } from "./api";
  import { ps } from "./player.svelte";
  import { formatTime } from "./format";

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
</script>

<div class="seek">
  <span class="time dim">{formatTime(shown)}</span>
  <Slider
    label="Position dans le morceau"
    value={shown}
    max={Math.max(ps.duration, 0.1)}
    step={0.5}
    disabled={ps.current === null}
    valueText="{formatTime(shown)} sur {formatTime(ps.duration)}"
    oninput={(v) => (dragging = v)}
    oncommit={seek}
  />
  <span class="time dim">{formatTime(ps.duration)}</span>
</div>

<style>
  .seek { display: flex; align-items: center; gap: var(--space-3); width: 100%; }
  .time { font-size: calc(var(--font-size-base) * 11 / 14); font-variant-numeric: tabular-nums; min-width: 38px; text-align: center; }
</style>
