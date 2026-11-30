<script lang="ts">
  import { Play } from "@lucide/svelte";
  import TrackList from "../TrackList.svelte";
  import Button from "../ui/Button.svelte";
  import { lib, libState, toItem, type Track } from "../library.svelte";
  import { player } from "../api";

  let tracks = $state<Track[]>([]);

  $effect(() => {
    void libState.version;
    lib.tracks({ favorites: true }).then((t) => (tracks = t));
  });
</script>

<section>
  <header>
    <h1>Favoris</h1>
    <Button variant="primary" disabled={!tracks.length} onclick={() => player({ type: "setQueue", items: tracks.filter((t) => !t.missing).map(toItem), start: 0, play: true })}>
      <Play size={16} /> Tout lire
    </Button>
  </header>
  {#if tracks.length === 0}
    <p class="dim">Aucun favori : cliquez sur le cœur d'un titre pour l'ajouter ici.</p>
  {:else}
    <div class="list"><TrackList {tracks} label="Favoris" /></div>
  {/if}
</section>

<style>
  section { height: 100%; display: flex; flex-direction: column; gap: var(--space-4); min-height: 0; }
  header { display: flex; align-items: center; justify-content: space-between; }
  h1 { font-size: calc(var(--font-size-base) * 28 / 14); }
  .list { flex: 1; min-height: 0; }
</style>
