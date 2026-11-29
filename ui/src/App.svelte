<script lang="ts">
  import { onMount } from "svelte";
  import TitleBar from "./lib/TitleBar.svelte";
  import Sidebar from "./lib/Sidebar.svelte";
  import PlayerBar from "./lib/PlayerBar.svelte";
  import QueuePanel from "./lib/QueuePanel.svelte";
  import Toasts from "./lib/ui/Toasts.svelte";
  import Home from "./lib/views/Home.svelte";
  import { nav } from "./lib/nav.svelte";
  import { ui } from "./lib/uiState.svelte";
  import { initPlayer } from "./lib/player.svelte";
  import { handleShortcut } from "./lib/shortcuts";

  onMount(() => {
    initPlayer();
  });
</script>

<svelte:window onkeydown={handleShortcut} />

<div class="shell">
  <TitleBar />
  <div class="body">
    <Sidebar />
    <main class="content">
      {#if nav.view === "home"}
        <Home />
      {:else}
        <h1>{nav.view}</h1>
      {/if}
    </main>
    {#if ui.queueOpen}<QueuePanel />{/if}
  </div>
  <PlayerBar />
  <Toasts />
</div>

<style>
  .shell { height: 100%; display: flex; flex-direction: column; }
  .body { flex: 1; display: flex; min-height: 0; }
  .content {
    flex: 1;
    min-width: 0;
    overflow: auto;
    background: var(--surface);
    border-top-left-radius: var(--radius-l);
    border-top-right-radius: var(--radius-l);
    padding: var(--space-5);
    backdrop-filter: blur(var(--blur));
  }
</style>
