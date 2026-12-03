<script lang="ts">
  import { X } from "@lucide/svelte";
  import IconButton from "./ui/IconButton.svelte";
  import LyricsView from "./LyricsView.svelte";
  import { ui } from "./uiState.svelte";
  import { frosted } from "./frost.svelte";
</script>

<aside class="lyrics" aria-label="Paroles" use:frosted>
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
    background: var(--content-bg);
    border: var(--content-border);
    border-radius: var(--side-radius);
    margin-left: max(0px, var(--space-2) - var(--shell-gap));
    min-height: 0;
    background-image: var(--panel-overlay);
    box-shadow: var(--content-shadow);
  }
  header { display: flex; align-items: center; justify-content: space-between; padding: var(--space-4) var(--space-4) var(--space-2); }
  h2 { font-size: calc(var(--font-size-base) * 16 / 14); }
</style>
