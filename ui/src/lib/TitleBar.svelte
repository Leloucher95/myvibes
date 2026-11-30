<script lang="ts">
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { Minus, Square, Copy, X } from "@lucide/svelte";
  import { onMount } from "svelte";

  const win = getCurrentWindow();
  let maximized = $state(false);

  onMount(() => {
    win.isMaximized().then((m) => (maximized = m));
    const un = win.onResized(async () => (maximized = await win.isMaximized()));
    return () => { un.then((f) => f()); };
  });
</script>

<header class="titlebar" data-tauri-drag-region>
  <div class="brand" data-tauri-drag-region>
    <svg viewBox="0 0 1024 1024" width="16" height="16" aria-hidden="true">
      <g fill="var(--c-accent)">
        <rect x="232" y="420" width="88" height="184" rx="44" /><rect x="368" y="300" width="88" height="424" rx="44" />
        <rect x="504" y="200" width="88" height="624" rx="44" /><rect x="640" y="340" width="88" height="344" rx="44" />
        <rect x="776" y="450" width="88" height="124" rx="44" />
      </g>
    </svg>
    <span data-tauri-drag-region>Myvibes</span>
  </div>
  <div class="controls">
    <button aria-label="Réduire" title="Réduire" onclick={() => win.minimize()}><Minus size={14} /></button>
    <button aria-label={maximized ? "Restaurer" : "Agrandir"} title={maximized ? "Restaurer" : "Agrandir"} onclick={() => win.toggleMaximize()}>
      {#if maximized}<Copy size={12} />{:else}<Square size={12} />{/if}
    </button>
    <button class="close" aria-label="Fermer" title="Fermer" onclick={() => win.close()}><X size={16} /></button>
  </div>
</header>

<style>
  .titlebar {
    height: var(--titlebar-h);
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding-left: var(--space-3);
    flex: none;
  }
  .brand { display: flex; align-items: center; gap: var(--space-2); font-size: calc(var(--font-size-base) * 12 / 14); color: var(--c-text-dim); font-weight: 600; letter-spacing: 0.02em; }
  .controls { display: flex; height: 100%; }
  .controls button {
    width: 46px;
    height: 100%;
    display: grid;
    place-items: center;
    border: 0;
    background: transparent;
    color: var(--c-text-dim);
    cursor: pointer;
    border-radius: 0;
  }
  .controls button:hover { background: var(--surface-2); color: var(--c-text); }
  .controls .close:hover { background: var(--c-close); color: var(--c-close-text); }
</style>
