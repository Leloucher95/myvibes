<script lang="ts">
  import { open } from "@tauri-apps/plugin-dialog";
  import { FolderOpen, RefreshCw } from "@lucide/svelte";
  import Button from "./ui/Button.svelte";
  import Select from "./ui/Select.svelte";
  import Help from "./ui/Help.svelte";
  import { dlState, dlPrefs, loadPrefs, savePref, refreshTools, updateYtdlp, FLOORS } from "./downloads.svelte";

  const tools = $derived(dlState.tools);

  loadPrefs();
  refreshTools();

  async function pickDest() {
    const d = await open({ directory: true, title: "Dossier où ranger les téléchargements" });
    if (typeof d === "string") await savePref("dest", d);
  }
</script>

<div class="block">
  <h2>Téléchargements</h2>
  <div class="grid">
    <span>Destination</span>
    <div class="row">
      <span class="path ellipsis" title={dlPrefs.dest}>{dlPrefs.dest || "Premier dossier de la bibliothèque"}</span>
      <Button onclick={pickDest}><FolderOpen size={14} /> Choisir</Button>
    </div>

    <label for="floor">Seuil minimal de qualité</label>
    <Select id="floor" value={dlPrefs.floor} options={FLOORS} onchange={(v) => savePref("floor", v)} />

    <div class="name"><label for="par">Téléchargements simultanés</label><Help id="downloads.parallel" /></div>
    <Select id="par" value={dlPrefs.parallel} options={["1", "2", "3", "4"].map((n) => ({ value: n, label: n }))} onchange={(v) => savePref("parallel", v)} />

    <label for="cand">Versions comparées par recherche</label>
    <Select id="cand" value={dlPrefs.candidates} options={["2", "4", "6", "8"].map((n) => ({ value: n, label: n }))} onchange={(v) => savePref("candidates", v)} />
  </div>
  <label class="check"><input type="checkbox" checked={dlPrefs.autoStart} onchange={(e) => savePref("autoStart", e.currentTarget.checked)} /> Lancer automatiquement le téléchargement de la meilleure version admise</label>
  <label class="check"><input type="checkbox" checked={dlPrefs.include8d} onchange={(e) => savePref("include8d", e.currentTarget.checked)} /> Proposer les versions 8D / binaurales déclarées (effet ajouté sur du stéréo, non vérifiable)</label>
  <label class="check"><input type="checkbox" checked={dlPrefs.soundcloud} onchange={(e) => savePref("soundcloud", e.currentTarget.checked)} /> Chercher aussi sur SoundCloud</label>

  {#if tools}
    <p class="dim small">
      Outils : yt-dlp {tools.ytdlp ?? "absent"}{tools.ownCopy ? " (copie Myvibes)" : tools.ytdlp ? " (système)" : ""} · FFmpeg {tools.ffmpeg ? "✓" : "absent"} ·
      FFprobe {tools.ffprobe ? "✓" : "absent"} · Deno {tools.deno ? "✓" : "absent (facultatif)"}
    </p>
    {#if tools.ytdlp}
      <div><Button disabled={tools.updating} onclick={updateYtdlp}><RefreshCw size={14} /> {tools.updating ? "Mise à jour…" : "Mettre à jour yt-dlp"}</Button></div>
      <p class="dim small">Myvibes met aussi sa copie de yt-dlp à jour automatiquement, au plus une fois par jour, quand aucun téléchargement n'est en cours.</p>
    {/if}
  {/if}
  <p class="dim small">Usage personnel : {dlPrefs.warningAccepted ? "avertissement accepté" : "avertissement non accepté (voir Téléchargements)"}.
    {#if dlPrefs.warningAccepted}<button class="link" onclick={() => savePref("warningAccepted", false)}>Réafficher</button>{/if}
  </p>
</div>

<style>
  .block { display: flex; flex-direction: column; gap: var(--space-2); }
  h2 { font-size: calc(var(--font-size-base) * 16 / 14); margin-bottom: var(--space-1); }
  .grid { display: grid; grid-template-columns: var(--form-label, 240px) minmax(0, 1fr); gap: var(--space-2) var(--space-4); align-items: center; }
  .grid :global(.sel) { justify-self: start; }
  .name { display: flex; align-items: center; gap: var(--space-1); }
  .row { display: flex; align-items: center; gap: var(--space-2); min-width: 0; }
  .path { flex: 1; min-width: 0; }
  .check { display: flex; align-items: center; gap: var(--space-2); }
  .small { font-size: calc(var(--font-size-base) * 12 / 14); margin: 0; }
  .link { border: 0; background: none; color: var(--on-glass-accent); cursor: pointer; padding: 0; text-decoration: underline; }
</style>
