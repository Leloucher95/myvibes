<script lang="ts">
  import { onMount } from "svelte";
  import TitleBar from "./lib/TitleBar.svelte";
  import Sidebar from "./lib/Sidebar.svelte";
  import PlayerBar from "./lib/PlayerBar.svelte";
  import ShellTools from "./lib/ShellTools.svelte";
  import QueuePanel from "./lib/QueuePanel.svelte";
  import LyricsPanel from "./lib/LyricsPanel.svelte";
  import PerfOverlay from "./lib/PerfOverlay.svelte";
  import ImmersiveMode from "./lib/ImmersiveMode.svelte";
  import ImmersiveHolo from "./lib/ImmersiveHolo.svelte";
  import { imm, initImmersive } from "./lib/immersive.svelte";
  import Toasts from "./lib/ui/Toasts.svelte";
  import Home from "./lib/views/Home.svelte";
  import Library from "./lib/views/Library.svelte";
  import Playlists from "./lib/views/Playlists.svelte";
  import Favorites from "./lib/views/Favorites.svelte";
  import Settings from "./lib/views/Settings.svelte";
  import Downloads from "./lib/views/Downloads.svelte";
  import Studio from "./lib/views/Studio.svelte";
  import { filming, initStudio, stopRecording, studio } from "./lib/studio.svelte";
  import { bridge, bridgeLeft, initBridge } from "./lib/bridge.svelte";
  import { initDownloads } from "./lib/downloads.svelte";
  import Background from "./lib/Background.svelte";
  import CommandPalette from "./lib/CommandPalette.svelte";
  import { currentLook, initAppearance, look, shownLook, shownShell, syncLook } from "./lib/appearance.svelte";
  import { Search } from "@lucide/svelte";
  import { frosted } from "./lib/frost.svelte";
  import { initLayout, suggestLayout } from "./lib/layout.svelte";
  import { layoutName } from "./lib/universe";

  // The depth of glass follows what the computer can afford (a moving background on an integrated GPU).
  $effect(() => {
    void look.bgAnimated;
    void look.integratedGpu;
    void look.activeId;
    syncLook();
  });

  let paletteOpen = $state(false);

  function onKey(e: KeyboardEvent) {
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "k") {
      e.preventDefault();
      paletteOpen = !paletteOpen;
      return;
    }
    // « / » goes to the search field of the Ondify shell, as it says.
    if (e.key === "/" && !typing(e) && shownShell() === "ondify") {
      e.preventDefault();
      document.getElementById("ondify-search")?.focus();
      return;
    }
    handleShortcut(e);
  }
  import { initLibrary } from "./lib/library.svelte";
  import { nav, searchLibrary } from "./lib/nav.svelte";
  import { ui } from "./lib/uiState.svelte";
  import { initPlayer, ps } from "./lib/player.svelte";
  import { trackCoverTint } from "./lib/coverTint";
  import { handleShortcut, typing } from "./lib/shortcuts";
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
    initStudio();
    initBridge();
    appInfo().then((i) => initUpdates(i.portable));
  });

  // A halo or the progress bar leans towards the colour of the cover that plays.
  $effect(() => trackCoverTint(ps.current?.cover));

  // Leaving the full screen (Échap, F11) ends a recording: the normal interface must not be filmed.
  $effect(() => {
    if (!imm.open) {
      stopRecording("le mode plein écran a été quitté");
      bridgeLeft("le mode plein écran de MyVibes a été quitté");
    }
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
      {#if shownShell() === "ondify"}
        <label class="find">
          <Search size={16} aria-hidden="true" />
          <input id="ondify-search" type="search" placeholder="Un titre, un artiste, un album, un genre…" aria-label="Rechercher dans la bibliothèque" aria-keyshortcuts="/" value={nav.libraryQuery} oninput={(e) => searchLibrary(e.currentTarget.value)} />
          <kbd aria-hidden="true">/</kbd>
        </label>
      {/if}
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
      {:else if nav.view === "studio"}
        <Studio />
      {:else}
        <Downloads />
      {/if}
    </main>
    <!-- One lyrics view at a time: the immersive mode has its own (shared state stays in settings). -->
    {#if ui.queueOpen}<QueuePanel />{:else if ui.lyricsOpen && !imm.open}<LyricsPanel />{/if}
    <aside class="rail" aria-label="Raccourcis" use:frosted><ShellTools /></aside>
  </div>
  <PlayerBar />
</div>
<!-- Outside the shell, which is hidden while the immersive mode is open. -->
<!-- Futuriste has a scene of its own; a narrow window falls back to the shared one, which shows one zone at a time. -->
{#if imm.open}{#if shownLook().universe === "orbital" && !imm.compact}<ImmersiveHolo />{:else}<ImmersiveMode />{/if}{/if}
<!-- While the full screen is filmed: no notification over it, and no hover state left by the mouse. -->
{#if filming(studio.phase) || bridge.filming}<div class="studio-shield" aria-hidden="true"></div>{:else}<Toasts />{/if}
{#if ui.perfOpen}<PerfOverlay />{/if}
<CommandPalette bind:open={paletteOpen} />

<style>
  .shell { height: 100%; display: flex; flex-direction: column; }
  .shell.away { display: none; }
  .studio-shield { position: fixed; inset: 0; z-index: 100; }
  /* A universe may set the modules of the shell apart (--shell-gap) or leave them flush. */
  .body { flex: 1; display: flex; min-height: 0; gap: var(--shell-gap); padding: 0 var(--shell-gap) var(--shell-gap) 0; }
  .content {
    flex: 1;
    min-width: 0;
    overflow: auto;
    background: var(--content-bg);
    border: var(--content-border);
    border-radius: var(--content-radius);
    padding: var(--space-5);
    background-image: var(--content-wash), var(--panel-overlay);
    box-shadow: var(--content-shadow);
  }
  /* The search field at the top of every page in the Ondify shell. */
  .find {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    width: min(100%, calc(var(--font-size-base) * 30));
    margin-bottom: var(--space-5);
    padding: 0 var(--space-2) 0 var(--space-3);
    border: 1px solid var(--c-border);
    border-radius: var(--radius-m);
    background: var(--surface-2);
    color: var(--on-glass-dim);
  }
  .find:focus-within { outline: 2px solid var(--c-focus); outline-offset: 2px; }
  .find input { flex: 1; min-width: 0; min-height: var(--hit); border: 0; background: none; color: var(--c-text); font: inherit; outline: none; }
  .find kbd { padding: 0 var(--space-1); border: 1px solid var(--c-border); border-radius: var(--radius-s); font: inherit; font-size: calc(var(--font-size-base) * 12 / 14); }
  /* The shortcuts of the player bar, in a capsule at the far end, where the composition has one. */
  .rail {
    display: var(--rail-display);
    flex-direction: column;
    align-self: flex-start;
    gap: var(--space-1);
    padding: var(--space-2) var(--space-1);
    background-color: var(--nav-bg);
    background-clip: padding-box;
    border: var(--nav-border);
    border-radius: var(--radius-pill);
    --frost: var(--nav-frost);
  }
</style>
