<script lang="ts">
  import { open } from "@tauri-apps/plugin-dialog";
  import { FolderOpen, RefreshCw } from "@lucide/svelte";
  import Button from "./ui/Button.svelte";
  import { dl, dlPrefs, loadPrefs, savePref, FLOORS, type ToolsStatus } from "./downloads.svelte";
  import { toast } from "./toast.svelte";

  let tools = $state<ToolsStatus | null>(null);
  let updating = $state(false);

  loadPrefs();
  dl.tools().then((t) => (tools = t));

  async function pickDest() {
    const d = await open({ directory: true, title: "Dossier où ranger les téléchargements" });
    if (typeof d === "string") await savePref("dest", d);
  }

  async function update() {
    updating = true;
    try {
      toast(await dl.updateYtdlp(), "success");
      tools = await dl.tools();
    } catch (e) {
      toast(String(e), "error");
    } finally {
      updating = false;
    }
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
    <select id="floor" value={dlPrefs.floor} onchange={(e) => savePref("floor", e.currentTarget.value)}>
      {#each FLOORS as f (f.value)}<option value={f.value}>{f.label}</option>{/each}
    </select>

    <label for="par">Téléchargements simultanés</label>
    <select id="par" value={dlPrefs.parallel} onchange={(e) => savePref("parallel", e.currentTarget.value)}>
      {#each ["1", "2", "3", "4"] as n (n)}<option value={n}>{n}</option>{/each}
    </select>

    <label for="cand">Versions comparées par recherche</label>
    <select id="cand" value={dlPrefs.candidates} onchange={(e) => savePref("candidates", e.currentTarget.value)}>
      {#each ["2", "4", "6", "8"] as n (n)}<option value={n}>{n}</option>{/each}
    </select>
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
      <div><Button disabled={updating} onclick={update}><RefreshCw size={14} /> {updating ? "Mise à jour…" : "Mettre à jour yt-dlp"}</Button></div>
    {/if}
  {/if}
  <p class="dim small">Usage personnel : {dlPrefs.warningAccepted ? "avertissement accepté" : "avertissement non accepté (voir Téléchargements)"}.
    {#if dlPrefs.warningAccepted}<button class="link" onclick={() => savePref("warningAccepted", false)}>Réafficher</button>{/if}
  </p>
</div>

<style>
  .block { display: flex; flex-direction: column; gap: var(--space-2); }
  h2 { font-size: 16px; margin-bottom: var(--space-1); }
  .grid { display: grid; grid-template-columns: 240px 1fr; gap: var(--space-2) var(--space-4); align-items: center; }
  .grid select { justify-self: start; }
  .row { display: flex; align-items: center; gap: var(--space-2); min-width: 0; }
  .path { flex: 1; min-width: 0; }
  .check { display: flex; align-items: center; gap: var(--space-2); }
  .small { font-size: 12px; margin: 0; }
  .link { border: 0; background: none; color: var(--c-accent); cursor: pointer; padding: 0; text-decoration: underline; }
</style>
