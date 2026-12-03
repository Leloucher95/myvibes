<script lang="ts">
  import { House, Library, ListMusic, Heart, Download, Settings } from "@lucide/svelte";
  import { nav, go, type View } from "./nav.svelte";

  const items: { view: View; label: string; icon: typeof House }[] = [
    { view: "home", label: "Accueil", icon: House },
    { view: "library", label: "Bibliothèque", icon: Library },
    { view: "playlists", label: "Playlists", icon: ListMusic },
    { view: "favorites", label: "Favoris", icon: Heart },
    { view: "downloads", label: "Téléchargements", icon: Download },
    { view: "settings", label: "Réglages", icon: Settings },
  ];
</script>

<nav class="sidebar" aria-label="Navigation principale">
  {#each items as it (it.view)}
    <button class="item" class:current={nav.view === it.view} aria-current={nav.view === it.view ? "page" : undefined} onclick={() => go(it.view)}>
      <it.icon size={18} />
      <span>{it.label}</span>
    </button>
  {/each}
  <p class="kbd dim">Ctrl+K : toutes les commandes</p>
</nav>

<style>
  .sidebar { width: var(--sidebar-w); padding: var(--space-2) var(--space-3); display: flex; flex-direction: column; gap: 2px; flex: none; }
  .item {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    min-height: 38px;
    padding: 0 var(--space-3);
    border: 0;
    border-radius: var(--nav-radius);
    background: transparent;
    font-family: var(--nav-font, inherit);
    text-transform: var(--nav-case);
    letter-spacing: var(--nav-track, inherit);
    color: var(--c-text-dim);
    cursor: pointer;
    text-align: left;
    transition: background var(--dur-fast), color var(--dur-fast);
  }
  .item:hover { background: var(--surface-bare); color: var(--c-text); }
  .current { background: var(--surface-bare); box-shadow: var(--nav-current-shadow); color: var(--c-text); font-weight: 600; }
  .current :global(svg) { color: var(--on-glass-accent); }
  .item :global(svg) { flex: none; }
  .kbd { margin-top: auto; font-size: calc(var(--font-size-base) * 11 / 14); padding: var(--space-2) var(--space-3); }
</style>
