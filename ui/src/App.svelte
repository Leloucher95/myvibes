<script lang="ts">
  import TitleBar from "./lib/TitleBar.svelte";
  import Sidebar from "./lib/Sidebar.svelte";
  import { nav } from "./lib/nav.svelte";
</script>

<div class="shell">
  <TitleBar />
  <div class="body">
    <Sidebar />
    <main class="content" aria-live="polite">
      <h1>{nav.view}</h1>
    </main>
  </div>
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
    padding: var(--space-5);
    backdrop-filter: blur(var(--blur));
  }
</style>
