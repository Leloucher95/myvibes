<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { onDestroy } from "svelte";
  import Help from "./ui/Help.svelte";
  import { on, player } from "./api";
  import { ps } from "./player.svelte";
  import { libState } from "./library.svelte";
  import { fmtDb } from "./eq";
  import { loudnessProgress, type LoudnessStatus } from "./loudness";
  import { toast } from "./toast.svelte";

  let status = $state<LoudnessStatus | null>(null);

  const refresh = () => invoke<LoudnessStatus>("loudness_status").then((s) => (status = s)).catch((e) => toast(String(e), "error"));

  // Again whenever the library changes: new files are to measure.
  $effect(() => {
    void libState.version;
    refresh();
  });
  const stop = on<LoudnessStatus>("loudness://progress", (s) => (status = s));
  onDestroy(() => stop.then((off) => off()));

  async function toggle(enabled: boolean) {
    if (status) status.enabled = enabled;
    await player({ type: "normalize", on: enabled });
    await refresh();
  }
</script>

<div class="block">
  <h2>Volume égal d'un morceau à l'autre</h2>
  <div class="line">
    <label class="check">
      <input id="audio-normalize" type="checkbox" checked={status?.enabled ?? false} disabled={!status} onchange={(e) => toggle(e.currentTarget.checked)} />
      Normaliser le volume (ReplayGain)
    </label>
    <Help id="audio.normalize" />
  </div>
  <p class="dim small">
    Myvibes mesure une fois la sonie de chaque morceau, en arrière-plan, puis ajuste le niveau à la lecture pour que tous sonnent aussi fort.
    La mesure est gardée dans la bibliothèque Myvibes : vos fichiers ne sont ni modifiés ni réétiquetés.
  </p>
  {#if status?.enabled}
    <p class="small" role="status">{loudnessProgress(status)}</p>
    {#if ps.current}
      <p class="dim small">
        Morceau en cours : {ps.gainDb === null ? "pas encore mesuré, lu tel quel." : `gain appliqué ${fmtDb(ps.gainDb)}.`}
      </p>
    {/if}
  {/if}
</div>

<style>
  .block { display: flex; flex-direction: column; gap: var(--space-2); margin-top: var(--space-5); }
  .block p { margin: 0; }
  h2 { font-size: calc(var(--font-size-base) * 16 / 14); margin-bottom: var(--space-1); }
  .line { display: flex; align-items: center; gap: var(--space-2); }
  .check { display: flex; align-items: center; gap: var(--space-2); font-weight: 600; }
  .small { font-size: calc(var(--font-size-base) * 12 / 14); }
</style>
