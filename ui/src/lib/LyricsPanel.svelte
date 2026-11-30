<script lang="ts">
  import { X } from "@lucide/svelte";
  import IconButton from "./ui/IconButton.svelte";
  import LyricsView from "./LyricsView.svelte";
  import { ui } from "./uiState.svelte";
</script>

<aside class="lyrics" aria-label="Paroles">
  <header>
    <h2>Paroles</h2>
    <IconButton label="Fermer les paroles" onclick={() => (ui.lyricsOpen = false)}><X size={16} /></IconButton>
  </header>
  <LyricsView />
</aside>

<style>
  .lyrics {
    width: 340px;
    flex: none;
    display: flex;
    flex-direction: column;
    background: var(--surface);
    border-top-left-radius: var(--radius-l);
    margin-left: var(--space-2);
    min-height: 0;
    background-image: var(--panel-overlay);
    backdrop-filter: var(--backdrop);
    box-shadow: var(--edge);
  }
  header { display: flex; align-items: center; justify-content: space-between; padding: var(--space-4) var(--space-4) var(--space-2); }
  h2 { font-size: calc(var(--font-size-base) * 16 / 14); }
</style>
