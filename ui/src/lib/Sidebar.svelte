<script lang="ts">
  import { House, Library, ListMusic, Heart, Download, Clapperboard, Settings } from "@lucide/svelte";
  import { nav, go, type View } from "./nav.svelte";
  import Cover from "./Cover.svelte";
  import { coverArt } from "./genCover";
  import TrackMenu, { type MenuEntry } from "./TrackMenu.svelte";
  import { frosted } from "./frost.svelte";
  import { libState, playFrom, recentTracks, toItem, type Track } from "./library.svelte";
  import { ps } from "./player.svelte";
  import { shownShell } from "./appearance.svelte";
  import SideLibrary from "./SideLibrary.svelte";

  const items: { view: View; label: string; icon: typeof House }[] = [
    { view: "home", label: "Accueil", icon: House },
    { view: "library", label: "Bibliothèque", icon: Library },
    { view: "playlists", label: "Playlists", icon: ListMusic },
    { view: "favorites", label: "Favoris", icon: Heart },
    { view: "downloads", label: "Téléchargements", icon: Download },
    { view: "studio", label: "Studio", icon: Clapperboard },
    { view: "settings", label: "Réglages", icon: Settings },
  ];

  // What was played last, for the compositions that give it a pane (`--recent-display`).
  let recent = $state<Track[]>([]);
  $effect(() => {
    void libState.version;
    void ps.current?.trackId;
    recentTracks(8).then((t) => (recent = t)).catch(() => (recent = []));
  });

  function recentEntry(target: HTMLElement): MenuEntry | null {
    const id = Number(target.closest<HTMLElement>("[data-recent-track]")?.dataset.recentTrack);
    const track = recent.find((t) => t.id === id);
    return track ? { item: toItem(track), track, play: () => playFrom(recent, track) } : null;
  }
</script>

<!-- One tinted panel in the Ondify shell (tokens/universes.css); otherwise bare, its panes are the panels. -->
<div class="sidebar" use:frosted>
  <nav class="pane" aria-label="Navigation principale" use:frosted>
    {#each items as it (it.view)}
      <button class="item" class:current={nav.view === it.view} aria-current={nav.view === it.view ? "page" : undefined} onclick={() => go(it.view)}>
        <it.icon size={18} />
        <span>{it.label}</span>
      </button>
    {/each}
    {#if shownShell() !== "ondify"}<p class="kbd dim">Ctrl+K : toutes les commandes</p>{/if}
  </nav>
  {#if shownShell() === "ondify"}
    <SideLibrary />
    <p class="kbd dim">Ctrl+K : toutes les commandes</p>
  {/if}
  <section class="pane recent" aria-labelledby="recent-title" use:frosted>
    <h2 id="recent-title">Écoutés récemment</h2>
    {#if recent.length === 0}<p class="dim empty">Rien pour l'instant.</p>{/if}
    <TrackMenu find={recentEntry}>
      <ul>
        {#each recent as t (t.id)}
          <li data-recent-track={t.id}>
            <button class="track" class:playing={ps.current?.trackId === t.id} onclick={() => playFrom(recent, t)} title="{t.title} — {t.artist}">
              <Cover path={t.cover} size={40} {...coverArt(t)} />
              <span class="names">
                <span class="t ellipsis">{t.title}</span>
                <span class="a ellipsis dim">{t.artist}</span>
              </span>
            </button>
          </li>
        {/each}
      </ul>
    </TrackMenu>
  </section>
</div>

<style>
  .sidebar {
    width: var(--sidebar-w);
    flex: none;
    display: flex;
    flex-direction: column;
    gap: var(--shell-gap);
    min-height: 0;
    margin-left: var(--nav-inset);
    padding: var(--sidebar-pad);
    background-color: var(--sidebar-bg);
    background-clip: padding-box;
    border: var(--sidebar-border);
    border-radius: var(--sidebar-radius);
    --frost: var(--sidebar-frost);
  }
  /* A pane of the side bar: bare by default, a panel of its own where the composition says so. */
  .pane {
    display: flex;
    flex-direction: column;
    gap: 2px;
    padding: var(--nav-pad);
    background-color: var(--nav-bg);
    background-clip: padding-box;
    border: var(--nav-border);
    border-radius: var(--nav-pane-radius);
    box-shadow: var(--nav-shadow);
    --frost: var(--nav-frost);
  }
  nav { flex: var(--nav-grow) 0 auto; }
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
  .item:hover { background: var(--nav-hover-bg); color: var(--c-text); }
  .item.current { background: var(--nav-current-bg); box-shadow: var(--nav-current-shadow); color: var(--c-text); font-weight: 600; }
  .current :global(svg) { color: var(--nav-current-icon); }
  .item :global(svg) { flex: none; }
  .kbd { margin-top: auto; font-size: calc(var(--font-size-base) * 11 / 14); padding: var(--space-2) var(--space-3); }

  .recent { display: var(--recent-display); flex: 1 1 0; min-height: 0; overflow: hidden auto; padding-top: var(--space-3); }
  h2 { font-size: calc(var(--font-size-base) * 13 / 14); font-weight: 600; padding: 0 var(--space-3) var(--space-2); }
  .empty { padding: 0 var(--space-3); font-size: calc(var(--font-size-base) * 12 / 14); }
  ul { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 2px; }
  .track {
    width: 100%;
    display: flex;
    align-items: center;
    gap: var(--space-3);
    padding: var(--space-1) var(--space-3) var(--space-1) var(--space-1);
    border: 0;
    border-radius: var(--nav-radius);
    background: transparent;
    color: inherit;
    font: inherit;
    text-align: left;
    cursor: pointer;
    transition: background var(--dur-fast);
  }
  .track:hover { background: var(--nav-hover-bg); }
  .playing .t { color: var(--on-glass-accent); }
  .track :global(.cover) { border-radius: 50%; }
  .names { min-width: 0; display: flex; flex-direction: column; }
  .t { font-weight: 600; }
  .a { font-size: calc(var(--font-size-base) * 12 / 14); }
</style>
