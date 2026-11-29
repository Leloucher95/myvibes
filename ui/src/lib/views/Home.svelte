<script lang="ts">
  import { open } from "@tauri-apps/plugin-dialog";
  import { FolderOpen } from "@lucide/svelte";
  import Button from "../ui/Button.svelte";
  import { playItems } from "../player.svelte";
  import type { QueueItem } from "../api";

  const AUDIO = ["mp3", "flac", "wav", "m4a", "aac", "ogg", "opus", "webm", "aiff", "aif"];

  async function openFiles() {
    const picked = await open({ multiple: true, filters: [{ name: "Audio", extensions: AUDIO }] });
    if (!picked) return;
    const paths = Array.isArray(picked) ? picked : [picked];
    const items: QueueItem[] = paths.map((p) => ({
      trackId: null,
      path: p,
      title: p.split(/[\\/]/).pop()!.replace(/\.[^.]+$/, ""),
      artist: "",
      album: "",
      duration: 0,
      cover: null,
    }));
    playItems(items);
  }
</script>

<section>
  <h1>Accueil</h1>
  <p class="dim">Lisez des fichiers sans les ajouter à la bibliothèque.</p>
  <Button onclick={openFiles}><FolderOpen size={16} /> Ouvrir des fichiers</Button>
</section>

<style>
  section { display: flex; flex-direction: column; align-items: flex-start; gap: var(--space-3); }
  h1 { font-size: 28px; }
</style>
