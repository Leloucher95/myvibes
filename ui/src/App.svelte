<script lang="ts">
  import { onMount } from "svelte";
  import TitleBar from "./lib/TitleBar.svelte";
  import Sidebar from "./lib/Sidebar.svelte";
  import PlayerBar from "./lib/PlayerBar.svelte";
  import QueuePanel from "./lib/QueuePanel.svelte";
  import LyricsPanel from "./lib/LyricsPanel.svelte";
  import PerfOverlay from "./lib/PerfOverlay.svelte";
  import ImmersiveMode from "./lib/ImmersiveMode.svelte";
  import { imm, initImmersive } from "./lib/immersive.svelte";
  import Toasts from "./lib/ui/Toasts.svelte";
  import Home from "./lib/views/Home.svelte";
  import Library from "./lib/views/Library.svelte";
  import Playlists from "./lib/views/Playlists.svelte";
  import Favorites from "./lib/views/Favorites.svelte";
  import Settings from "./lib/views/Settings.svelte";
  import Downloads from "./lib/views/Downloads.svelte";
  import { initDownloads } from "./lib/downloads.svelte";
  import Background from "./lib/Background.svelte";
  import CommandPalette from "./lib/CommandPalette.svelte";
  import { currentLook, initAppearance, refreshGlass, shownLook } from "./lib/appearance.svelte";
  import { frosted } from "./lib/frost.svelte";
  import { applyLook } from "./lib/universe";
  import { initLayout, suggestLayout } from "./lib/layout.svelte";
  import { layoutName } from "./lib/universe";

  // The depth of glass follows what the computer can afford (a moving background on an integrated GPU).
  $effect(() => {
    applyLook(shownLook());
    refreshGlass();
  });

  let paletteOpen = $state(false);

  function onKey(e: KeyboardEvent) {
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "k") {
      e.preventDefault();
      paletteOpen = !paletteOpen;
      return;
    }
    handleShortcut(e);
  }
  import { initLibrary } from "./lib/library.svelte";
  import { nav } from "./lib/nav.svelte";
  import { ui } from "./lib/uiState.svelte";
  import { initPlayer } from "./lib/player.svelte";
  import { handleShortcut } from "./lib/shortcuts";
  import { initUpdates } from "./lib/updates.svelte";
  import { initScene } from "./lib/scene.svelte";
  import { initCombos } from "./lib/combos.svelte";
  import { initViz } from "./lib/viz/store.svelte";
  import { initHelp } from "./lib/help/store.svelte";
  import { initTypo } from "./lib/typo.svelte";
  import { initWindowState } from "./lib/windowState.svelte";
  import { appInfo, player } from "./lib/api";

  onMount(() => {
    initWindowState();
    initAppearance();
    initScene();
    initCombos();
    initViz();
    initHelp();
    initTypo();
    // A WebView reload must not leave the equalizer bypassed by an unfinished comparison.
    player({ type: "eqBypass", on: false });
    initImmersive();
    initLayout();
    initPlayer();
    initLibrary();
    initDownloads();
    appInfo().then((i) => initUpdates(i.portable));
  });

  // Until the user picks a home layout, the one the active theme suggests is shown (never saved).
  $effect(() => suggestLayout(layoutName(currentLook())));
</script>

<svelte:window onkeydown={onKey} />

<Background />
<!-- Not drawn at all while the immersive mode is open: nothing of the normal interface (title bar, panels) shows through. -->
<div class="shell" class:away={imm.open} inert={imm.open}>
  <TitleBar />
  <div class="body">
    <Sidebar />
    <main class="content" use:frosted>
      {#if nav.view === "home"}
        <Home />
      {:else if nav.view === "library"}
        <Library />
      {:else if nav.view === "playlists"}
        <Playlists />
      {:else if nav.view === "favorites"}
        <Favorites />
      {:else if nav.view === "settings"}
        <Settings />
      {:else}
        <Downloads />
      {/if}
    </main>
    <!-- One lyrics view at a time: the immersive mode has its own (shared state stays in settings). -->
    {#if ui.queueOpen}<QueuePanel />{:else if ui.lyricsOpen && !imm.open}<LyricsPanel />{/if}
  </div>
  <PlayerBar />
</div>
<!-- Outside the shell, which is hidden while the immersive mode is open. -->
{#if imm.open}<ImmersiveMode />{/if}
<Toasts />
{#if ui.perfOpen}<PerfOverlay />{/if}
<CommandPalette bind:open={paletteOpen} />

<style>
  .shell { height: 100%; display: flex; flex-direction: column; }
  .shell.away { display: none; }
  .body { flex: 1; display: flex; min-height: 0; }
  .content {
    flex: 1;
    min-width: 0;
    overflow: auto;
    background: var(--surface);
    border-top-left-radius: var(--radius-l);
    border-top-right-radius: var(--radius-l);
    padding: var(--space-5);
    background-image: var(--panel-overlay);
    box-shadow: var(--edge);
  }
</style>
