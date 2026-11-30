<script lang="ts">
  import { open } from "@tauri-apps/plugin-dialog";
  import { FolderPlus, RefreshCw, Trash2, TriangleAlert } from "@lucide/svelte";
  import Button from "../ui/Button.svelte";
  import IconButton from "../ui/IconButton.svelte";
  import Modal from "../ui/Modal.svelte";
  import DownloadSettings from "../DownloadSettings.svelte";
  import AppearanceSettings from "../AppearanceSettings.svelte";
  import BackgroundSettings from "../BackgroundSettings.svelte";
  import AudioSettings from "../AudioSettings.svelte";
  import VisualizerSettings from "../VisualizerSettings.svelte";
  import TypographySettings from "../TypographySettings.svelte";
  import Select from "../ui/Select.svelte";
  import { help, setHelpLevel } from "../help/store.svelte";
  import { LEVELS, type HelpLevel } from "../help/texts";
  import { lib, libState, type Folder, type Track } from "../library.svelte";
  import { appInfo, type AppInfo } from "../api";
  import { formatTime } from "../format";
  import { toast } from "../toast.svelte";
  import { upd, checkUpdates, installUpdate } from "../updates.svelte";
  import { timeAgo } from "../format";

  let folders = $state<Folder[]>([]);
  let info = $state<AppInfo | null>(null);
  let dupes = $state<Track[][] | null>(null);
  let dupesOpen = $state(false);
  let removing = $state<Folder | null>(null);

  $effect(() => {
    void libState.version;
    lib.folders().then((f) => (folders = f));
  });
  appInfo().then((i) => (info = i));

  async function addFolder() {
    const dir = await open({ directory: true, title: "Choisir un dossier de musique" });
    if (typeof dir !== "string") return;
    try {
      await lib.addFolder(dir);
      folders = await lib.folders();
    } catch (e) {
      toast(String(e), "error");
    }
  }

  async function confirmRemove() {
    if (!removing) return;
    await lib.removeFolder(removing.id);
    removing = null;
    folders = await lib.folders();
  }

  async function findDupes() {
    dupes = await lib.duplicates();
    dupesOpen = true;
  }
</script>

<section>
  <h1>Réglages</h1>

  <div id="set-appearance" class="anchor"><AppearanceSettings /></div>

  <div id="set-background" class="anchor"><BackgroundSettings /></div>

  <div id="set-typography" class="anchor"><TypographySettings /></div>

  <div id="set-audio" class="anchor"><AudioSettings /></div>

  <div id="set-visualizer" class="anchor"><VisualizerSettings /></div>

  <div id="set-help" class="block anchor">
    <h2>Explications</h2>
    <p class="dim">L'icône d'information à côté d'un réglage ouvre son explication, au clic ou au survol.</p>
    <div class="row helplevel">
      <label for="help-level">Niveau des explications</label>
      <Select id="help-level" value={help.level} options={LEVELS.map((l) => ({ value: l.id, label: l.label }))} onchange={(v) => setHelpLevel(v as HelpLevel)} />
    </div>
  </div>

  <div id="set-folders" class="block anchor">
    <h2>Dossiers de musique</h2>
    <p class="dim">Myvibes lit ces dossiers et leurs sous-dossiers. Vos fichiers ne sont jamais déplacés ni modifiés.</p>
    <ul class="folders">
      {#each folders as f (f.id)}
        <li>
          {#if !f.exists}<TriangleAlert size={16} class="warn" aria-label="Dossier introuvable" />{/if}
          <span class="path ellipsis" title={f.path}>{f.path}</span>
          <span class="dim">{f.tracks} titre(s)</span>
          <IconButton size="s" label="Retirer le dossier {f.path}" onclick={() => (removing = f)}><Trash2 size={14} /></IconButton>
        </li>
      {:else}
        <li class="dim">Aucun dossier.</li>
      {/each}
    </ul>
    <div class="row">
      <Button onclick={addFolder}><FolderPlus size={16} /> Ajouter un dossier</Button>
      <Button disabled={libState.scanning} onclick={() => lib.scan()}><RefreshCw size={16} /> {libState.scanning ? "Analyse en cours…" : "Analyser maintenant"}</Button>
      <Button variant="ghost" onclick={findDupes}>Rechercher les doublons</Button>
    </div>
  </div>

  <div id="set-downloads" class="anchor"><DownloadSettings /></div>

  {#if info}
    <div id="set-about" class="block anchor">
      <h2>À propos</h2>
      <p class="dim">Myvibes {info.version} · édition {info.portable ? "portable" : "installée"}</p>
      <p class="dim small">Données : {info.dataDir}</p>
      {#if info.portable}
        <p class="dim small">Édition portable : mettez-la à jour en remplaçant son dossier (vos données dans <code>data\</code> restent).</p>
      {:else}
        <p class="dim small">
          Mises à jour signées : chaque paquet est vérifié avec la clé publique de Myvibes avant installation.
          {#if upd.checkedAt}Dernière vérification {timeAgo(upd.checkedAt)}.{/if}
        </p>
        {#if upd.available}
          <div class="update" role="status">
            <strong>Myvibes {upd.available.version} est disponible</strong>
            {#if upd.available.notes}<p class="small notes">{upd.available.notes}</p>{/if}
            {#if upd.installing}
              <p class="dim small">Téléchargement… {upd.total ? `${Math.round((upd.done / upd.total) * 100)} %` : ""} — Myvibes redémarrera tout seul.</p>
            {:else}
              <div><Button variant="primary" onclick={installUpdate}>Installer et redémarrer</Button></div>
            {/if}
          </div>
        {/if}
        <div><Button disabled={upd.checking || upd.installing} onclick={() => checkUpdates(true)}><RefreshCw size={16} /> {upd.checking ? "Vérification…" : "Rechercher une mise à jour"}</Button></div>
      {/if}
    </div>
  {/if}
</section>

<Modal bind:open={dupesOpen} title="Doublons" description="Même artiste et même titre, durées à moins de 2 secondes. Rien n'est supprimé automatiquement." width={640}>
  {#if dupes && dupes.length === 0}
    <p>Aucun doublon trouvé.</p>
  {:else if dupes}
    <ul class="dupes">
      {#each dupes as g, i (i)}
        <li>
          <strong>{g[0].artist} — {g[0].title}</strong>
          {#each g as t (t.id)}
            <div class="dim small">{formatTime(t.duration)} · {t.codec ?? "?"} · {t.path}</div>
          {/each}
        </li>
      {/each}
    </ul>
  {/if}
</Modal>

<Modal open={removing !== null} title="Retirer ce dossier ?" description="Ses titres quittent la bibliothèque (et les playlists). Les fichiers restent sur le disque.">
  <p class="small">{removing?.path}</p>
  <div class="row end">
    <Button variant="ghost" onclick={() => (removing = null)}>Annuler</Button>
    <Button variant="danger" onclick={confirmRemove}>Retirer</Button>
  </div>
</Modal>

<style>
  section { display: flex; flex-direction: column; gap: var(--space-5); max-width: 860px; }
  h1 { font-size: calc(var(--font-size-base) * 28 / 14); }
  h2 { font-size: calc(var(--font-size-base) * 16 / 14); margin-bottom: var(--space-1); }
  .anchor { scroll-margin-top: var(--space-4); border-radius: var(--radius-m); transition: box-shadow var(--dur-med) ease-out; }
  .anchor:global(.flash) { box-shadow: 0 0 0 2px var(--c-accent); }
  .block { display: flex; flex-direction: column; gap: var(--space-2); }
  .block p { margin: 0; }
  .folders { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: var(--space-1); }
  .folders li { display: flex; align-items: center; gap: var(--space-3); padding: var(--space-2) var(--space-3); background: var(--surface-2); border-radius: var(--radius-s); }
  .folders :global(.warn) { color: var(--c-warning); flex: none; }
  .path { flex: 1; min-width: 0; }
  .row { display: flex; gap: var(--space-2); flex-wrap: wrap; }
  .end { justify-content: flex-end; }
  .helplevel { align-items: center; gap: var(--space-3); }
  .small { font-size: calc(var(--font-size-base) * 12 / 14); word-break: break-all; }
  .update { display: flex; flex-direction: column; gap: var(--space-2); padding: var(--space-3) var(--space-4); border: 1px solid var(--c-accent); border-radius: var(--radius-m); background: var(--surface-2); }
  .notes { white-space: pre-line; }
  .dupes { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: var(--space-3); user-select: text; }
</style>
