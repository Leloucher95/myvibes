<script lang="ts">
  import { open } from "@tauri-apps/plugin-dialog";
  import { FolderPlus, RefreshCw, Trash2, TriangleAlert } from "@lucide/svelte";
  import Button from "../ui/Button.svelte";
  import IconButton from "../ui/IconButton.svelte";
  import Modal from "../ui/Modal.svelte";
  import DownloadSettings from "../DownloadSettings.svelte";
  import AppearanceSettings from "../AppearanceSettings.svelte";
  import AudioSettings from "../AudioSettings.svelte";
  import { lib, libState, type Folder, type Track } from "../library.svelte";
  import { appInfo, type AppInfo } from "../api";
  import { formatTime } from "../format";
  import { toast } from "../toast.svelte";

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

  <AppearanceSettings />

  <AudioSettings />

  <div class="block">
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

  <DownloadSettings />

  {#if info}
    <div class="block">
      <h2>À propos</h2>
      <p class="dim">Myvibes {info.version} · édition {info.portable ? "portable" : "installée"}</p>
      <p class="dim small">Données : {info.dataDir}</p>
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
  h1 { font-size: 28px; }
  h2 { font-size: 16px; margin-bottom: var(--space-1); }
  .block { display: flex; flex-direction: column; gap: var(--space-2); }
  .block p { margin: 0; }
  .folders { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: var(--space-1); }
  .folders li { display: flex; align-items: center; gap: var(--space-3); padding: var(--space-2) var(--space-3); background: var(--surface-2); border-radius: var(--radius-s); }
  .folders :global(.warn) { color: var(--c-warning); flex: none; }
  .path { flex: 1; min-width: 0; }
  .row { display: flex; gap: var(--space-2); flex-wrap: wrap; }
  .end { justify-content: flex-end; }
  .small { font-size: 12px; word-break: break-all; }
  .dupes { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: var(--space-3); user-select: text; }
</style>
