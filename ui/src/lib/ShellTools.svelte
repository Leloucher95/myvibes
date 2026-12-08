<script lang="ts">
  import { ListMusic, PictureInPicture2, MicVocal, Maximize2 } from "@lucide/svelte";
  import IconButton from "./ui/IconButton.svelte";
  import { openImmersive } from "./immersive.svelte";
  import { ui } from "./uiState.svelte";
</script>

<!-- The four shortcuts of the shell: in the player bar, or in a rail of their own where a composition has one. -->
<IconButton label="Paroles" active={ui.lyricsOpen && !ui.queueOpen} onclick={() => { ui.lyricsOpen = !(ui.lyricsOpen && !ui.queueOpen); ui.queueOpen = false; }}><MicVocal size={18} /></IconButton>
<IconButton label="File d'attente" active={ui.queueOpen} onclick={() => { ui.queueOpen = !ui.queueOpen; if (ui.queueOpen) ui.lyricsOpen = false; }}><ListMusic size={18} /></IconButton>
<IconButton label="Mini-lecteur" onclick={() => ui.openMini()}><PictureInPicture2 size={18} /></IconButton>
<IconButton label="Mode immersif (F11)" onclick={openImmersive}><Maximize2 size={18} /></IconButton>
