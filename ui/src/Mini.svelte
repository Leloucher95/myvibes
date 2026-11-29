<script lang="ts">
  import { onMount } from "svelte";
  import MiniPlayer from "./lib/MiniPlayer.svelte";
  import { initPlayer } from "./lib/player.svelte";
  import { handleShortcut } from "./lib/shortcuts";

  onMount(() => {
    initPlayer();
  });
</script>

<svelte:window onkeydown={handleShortcut} />
<MiniPlayer />
