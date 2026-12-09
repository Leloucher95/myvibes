<script lang="ts">
  import { Play, Pause, SkipBack, SkipForward, X, Maximize2 } from "@lucide/svelte";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { WebviewWindow } from "@tauri-apps/api/webviewWindow";
  import IconButton from "./ui/IconButton.svelte";
  import Cover from "./Cover.svelte";
  import { coverSeed } from "./genCover";
  import { player } from "./api";
  import { ps } from "./player.svelte";

  const win = getCurrentWindow();
  const pct = $derived(ps.duration > 0 ? (ps.position / ps.duration) * 100 : 0);

  async function showMain() {
    const main = await WebviewWindow.getByLabel("main");
    await main?.show();
    await main?.setFocus();
  }
</script>

<div class="mini" data-tauri-drag-region>
  <Cover path={ps.current?.cover} size={72} seed={ps.current ? coverSeed(ps.current) : undefined} title={ps.current?.title} />
  <div class="body" data-tauri-drag-region>
    <div class="t ellipsis" data-tauri-drag-region>{ps.current?.title ?? "Aucune lecture"}</div>
    <div class="a ellipsis dim" data-tauri-drag-region>{ps.current?.artist ?? ""}</div>
    <div class="ctrl">
      <IconButton size="s" label="Précédent" onclick={() => player({ type: "prev" })}><SkipBack size={16} /></IconButton>
      <IconButton label={ps.status === "playing" ? "Pause" : "Lecture"} onclick={() => player({ type: "toggle" })}>
        {#if ps.status === "playing"}<Pause size={18} />{:else}<Play size={18} />{/if}
      </IconButton>
      <IconButton size="s" label="Suivant" onclick={() => player({ type: "next" })}><SkipForward size={16} /></IconButton>
    </div>
  </div>
  <div class="side">
    <IconButton size="s" label="Fermer le mini-lecteur" onclick={() => win.close()}><X size={14} /></IconButton>
    <IconButton size="s" label="Ouvrir Myvibes" onclick={showMain}><Maximize2 size={14} /></IconButton>
  </div>
  <div class="progress" style:width="{pct}%" aria-hidden="true"></div>
</div>

<style>
  .mini {
    position: relative;
    height: 100%;
    display: flex;
    align-items: center;
    gap: var(--space-3);
    padding: var(--space-3) var(--space-2) var(--space-3) var(--space-3);
    background: var(--c-surface);
    overflow: hidden;
  }
  .body { flex: 1; min-width: 0; }
  .t { font-weight: 600; }
  .a { font-size: calc(var(--font-size-base) * 12 / 14); }
  .ctrl { display: flex; align-items: center; gap: var(--space-1); margin-top: var(--space-1); }
  .side { display: flex; flex-direction: column; align-self: stretch; justify-content: space-between; }
  .progress { position: absolute; left: 0; bottom: 0; height: 3px; background: var(--c-accent); }

  /* Universes (look.mini). The window is opaque: "glass" keeps the lit edge, not the transparency. */
  :global(html[data-mini="glass"]) .mini { background: var(--c-surface-2); box-shadow: var(--edge); }
  :global(html[data-mini="holo"]) .mini { background-color: var(--c-bg); background-image: var(--panel-overlay); box-shadow: var(--edge); }
  :global(html[data-mini="holo"]) .progress { box-shadow: 0 0 var(--space-2) var(--c-accent); }
  :global(html[data-mini="holo"]) .t, :global(html[data-mini="modular"]) .t, :global(html[data-mini="analog"]) .t { font-family: var(--font-display); }
  :global(html[data-mini="modular"]) .mini { background: var(--c-bg); box-shadow: inset 0 0 0 1px var(--c-border); }
  :global(html[data-mini="modular"]) .body { padding: var(--space-2); border-radius: var(--radius-s); background: var(--c-surface); box-shadow: var(--edge); }
  :global(html[data-mini="modular"]) .progress, :global(html[data-mini="analog"]) .progress { height: var(--space-1); }
  :global(html[data-mini="analog"]) .mini { background-color: var(--c-surface-2); background-image: var(--panel-overlay); box-shadow: var(--edge); }
  :global(html[data-mini="dark"]) .mini { background: var(--c-bg); }
  :global(html[data-mini="dark"]) .progress { height: 2px; }
</style>
