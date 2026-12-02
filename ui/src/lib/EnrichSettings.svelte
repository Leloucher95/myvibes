<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { onDestroy } from "svelte";
  import { Undo2 } from "@lucide/svelte";
  import Button from "./ui/Button.svelte";
  import Help from "./ui/Help.svelte";
  import Modal from "./ui/Modal.svelte";
  import { on } from "./api";
  import { libState } from "./library.svelte";
  import { enrichProgress, type EnrichStatus } from "./loudness";
  import { toast } from "./toast.svelte";

  let status = $state<EnrichStatus | null>(null);
  let confirmUndo = $state(false);

  const refresh = () => invoke<EnrichStatus>("enrich_status").then((s) => (status = s)).catch((e) => toast(String(e), "error"));

  $effect(() => {
    void libState.version;
    refresh();
  });
  const stop = on<EnrichStatus>("enrich://progress", (s) => (status = s));
  onDestroy(() => stop.then((off) => off()));

  async function toggle(enabled: boolean) {
    try {
      status = await invoke<EnrichStatus>("enrich_set", { on: enabled });
    } catch (e) {
      toast(String(e), "error");
      refresh();
    }
  }

  async function undo() {
    confirmUndo = false;
    try {
      const restored = await invoke<number>("enrich_undo");
      toast(`${restored} titre(s) remis tels que leurs fichiers les décrivent.`, "success");
    } catch (e) {
      toast(String(e), "error");
    }
    refresh();
  }
</script>

<div class="block">
  <h2>Informations manquantes</h2>
  <div class="line">
    <label class="check">
      <input id="library-enrich" type="checkbox" checked={status?.enabled ?? false} disabled={!status} onchange={(e) => toggle(e.currentTarget.checked)} />
      Compléter en ligne l'album, l'année et la pochette
    </label>
    <Help id="library.enrich" />
  </div>
  <p class="dim small">
    Désactivé par défaut. Activé, Myvibes envoie l'artiste et le titre des morceaux incomplets à MusicBrainz, puis demande la pochette à la Cover Art Archive.
    Seuls les champs vides sont remplis, dans la bibliothèque Myvibes : vos fichiers ne sont jamais modifiés. Dans le doute, rien n'est rempli.
  </p>
  {#if status && (status.enabled || status.lookedUp > 0)}
    <p class="small" role="status">{enrichProgress(status)}</p>
  {/if}
  {#if status && status.completed > 0}
    <div><Button variant="ghost" onclick={() => (confirmUndo = true)}><Undo2 size={14} /> Retirer ce qui a été complété</Button></div>
  {/if}
</div>

<Modal bind:open={confirmUndo} title="Retirer ce qui a été complété ?" description="L'album, l'année et la pochette trouvés en ligne sont retirés, et la recherche en ligne est désactivée. Les morceaux que vous avez corrigés vous-même gardent leurs informations.">
  <div class="line end">
    <Button variant="ghost" onclick={() => (confirmUndo = false)}>Annuler</Button>
    <Button variant="danger" onclick={undo}>Retirer</Button>
  </div>
</Modal>

<style>
  .block { display: flex; flex-direction: column; gap: var(--space-2); margin-top: var(--space-5); }
  .block p { margin: 0; }
  h2 { font-size: calc(var(--font-size-base) * 16 / 14); margin-bottom: var(--space-1); }
  .line { display: flex; align-items: center; gap: var(--space-2); }
  .end { justify-content: flex-end; }
  .check { display: flex; align-items: center; gap: var(--space-2); font-weight: 600; }
  .small { font-size: calc(var(--font-size-base) * 12 / 14); }
</style>
