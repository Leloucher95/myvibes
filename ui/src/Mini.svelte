<script lang="ts">
  import { onMount } from "svelte";
  import MiniPlayer from "./lib/MiniPlayer.svelte";
  import { initPlayer } from "./lib/player.svelte";
  import { loadTheme } from "./lib/appearance.svelte";
  import { initTypo } from "./lib/typo.svelte";
  import { on } from "./lib/api";
  import { handleShortcut } from "./lib/shortcuts";

  onMount(() => {
    initPlayer();
    // Same theme, universe and typography as the main window, and it follows their changes.
    const load = () => {
      loadTheme();
      initTypo();
    };
    load();
    const un = on("appearance://changed", load);
    return () => void un.then((f) => f());
  });
</script>

<svelte:window onkeydown={handleShortcut} />
<MiniPlayer />
