<script lang="ts">
  import Modal from "./ui/Modal.svelte";
  import Button from "./ui/Button.svelte";
  import { lib, libState, type Track } from "./library.svelte";
  import { toast } from "./toast.svelte";

  let { open = $bindable(false), track }: { open: boolean; track: Track | null } = $props();

  let form = $state({ title: "", artist: "", album: "", albumArtist: "", genre: "", year: "", trackNo: "", discNo: "" });

  $effect(() => {
    if (open && track) {
      form = {
        title: track.title,
        artist: track.artist,
        album: track.album,
        albumArtist: track.albumArtist ?? "",
        genre: track.genre ?? "",
        year: track.year?.toString() ?? "",
        trackNo: track.trackNo?.toString() ?? "",
        discNo: track.discNo?.toString() ?? "",
      };
    }
  });

  const num = (s: string) => (s.trim() === "" || Number.isNaN(Number(s)) ? null : Math.trunc(Number(s)));

  async function save(e: SubmitEvent) {
    e.preventDefault();
    if (!track) return;
    try {
      await lib.updateTrack(track.id, {
        title: form.title,
        artist: form.artist,
        album: form.album,
        albumArtist: form.albumArtist || null,
        genre: form.genre || null,
        year: num(form.year),
        trackNo: num(form.trackNo),
        discNo: num(form.discNo),
      });
      libState.version++;
      open = false;
      toast("Informations enregistrées.", "success");
    } catch (err) {
      toast(String(err), "error");
    }
  }
</script>

<Modal bind:open title="Modifier les informations" description="Seule la bibliothèque Myvibes est modifiée : le fichier audio reste intact.">
  <form onsubmit={save}>
    <label>Titre <input type="text" bind:value={form.title} required /></label>
    <label>Artiste <input type="text" bind:value={form.artist} /></label>
    <label>Album <input type="text" bind:value={form.album} /></label>
    <label>Artiste de l'album <input type="text" bind:value={form.albumArtist} /></label>
    <label>Genre <input type="text" bind:value={form.genre} placeholder="Plusieurs : Jazz; Soul" /></label>
    <div class="row3">
      <label>Année <input type="number" bind:value={form.year} /></label>
      <label>Piste <input type="number" bind:value={form.trackNo} /></label>
      <label>Disque <input type="number" bind:value={form.discNo} /></label>
    </div>
    {#if track}<p class="dim path">{track.path}</p>{/if}
    <div class="actions">
      <Button type="button" variant="ghost" onclick={() => (open = false)}>Annuler</Button>
      <Button type="submit" variant="primary">Enregistrer</Button>
    </div>
  </form>
</Modal>

<style>
  form { display: flex; flex-direction: column; gap: var(--space-3); }
  label { display: flex; flex-direction: column; gap: var(--space-1); font-size: calc(var(--font-size-base) * 12 / 14); color: var(--c-text-dim); }
  label input { color: var(--c-text); font-size: var(--font-size-base); }
  .row3 { display: grid; grid-template-columns: repeat(3, 1fr); gap: var(--space-3); }
  .path { font-size: calc(var(--font-size-base) * 11 / 14); word-break: break-all; user-select: text; }
  .actions { display: flex; justify-content: flex-end; gap: var(--space-2); }
</style>
