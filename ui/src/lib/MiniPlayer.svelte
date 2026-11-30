<script lang="ts">
  import { Play, Pause, SkipBack, SkipForward, X, Maximize2 } from "@lucide/svelte";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { WebviewWindow } from "@tauri-apps/api/webviewWindow";
  import IconButton from "./ui/IconButton.svelte";
  import Cover from "./Cover.svelte";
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
  <Cover path={ps.current?.cover} size={72} />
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
</style>
