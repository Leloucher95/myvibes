<script lang="ts">
  import { X, GripVertical } from "@lucide/svelte";
  import IconButton from "./ui/IconButton.svelte";
  import Cover from "./Cover.svelte";
  import { coverSeed } from "./genCover";
  import TrackMenu, { queueEntry } from "./TrackMenu.svelte";
  import { player } from "./api";
  import { queue, ps } from "./player.svelte";
  import { formatTime } from "./format";
  import { ui } from "./uiState.svelte";
  import { frosted } from "./frost.svelte";

  let dragFrom = $state<number | null>(null);

  // Three parts, like most players: what plays now, what comes next, what already played.
  // In shuffle the list order is not the play order, so the rest stays one block.
  const all = $derived(queue.items.map((item, i) => ({ item, i })));
  const cur = $derived(queue.index ?? -1);
  const now = $derived(all.filter((e) => e.i === cur));
  const next = $derived(ps.shuffle ? all.filter((e) => e.i !== cur) : all.filter((e) => e.i > cur));
  const played = $derived(ps.shuffle ? [] : all.filter((e) => e.i < cur));

  function onKey(e: KeyboardEvent, i: number) {
    if (e.altKey && (e.key === "ArrowUp" || e.key === "ArrowDown")) {
      e.preventDefault();
      const to = e.key === "ArrowUp" ? i - 1 : i + 1;
      if (to >= 0 && to < queue.items.length) player({ type: "move", from: i, to });
    } else if (e.key === "Delete") {
      player({ type: "remove", index: i });
    }
  }
</script>

<aside class="queue" aria-label="File d'attente" use:frosted>
  <header>
    <h2>File d'attente</h2>
    <IconButton label="Fermer la file d'attente" onclick={() => (ui.queueOpen = false)}><X size={16} /></IconButton>
  </header>
  <p class="hint dim">Entrée : lire · Alt+↑/↓ : déplacer · Suppr : retirer · clic droit : menu</p>
  {#snippet rows(list: { item: (typeof queue.items)[number]; i: number }[])}
    <ol>
      {#each list as { item, i } (i + item.path)}
        <li
          class:current={i === queue.index}
          data-queue-index={i}
          draggable="true"
          ondragstart={() => (dragFrom = i)}
          ondragover={(e) => e.preventDefault()}
          ondrop={() => {
            if (dragFrom !== null && dragFrom !== i) player({ type: "move", from: dragFrom, to: i });
            dragFrom = null;
          }}
        >
          <span class="grip dim" aria-hidden="true"><GripVertical size={14} /></span>
          <button
            class="row"
            aria-current={i === queue.index ? "true" : undefined}
            onclick={() => player({ type: "jump", index: i })}
            onkeydown={(e) => onKey(e, i)}
          >
            <Cover path={item.cover} size={36} seed={coverSeed(item)} title={item.title} />
            <span class="meta">
              <span class="t ellipsis">{item.title}</span>
              <span class="a ellipsis dim">{item.artist}</span>
            </span>
            <span class="d dim">{formatTime(item.duration)}</span>
          </button>
          <IconButton size="s" label="Retirer {item.title} de la file" onclick={() => player({ type: "remove", index: i })}>
            <X size={14} />
          </IconButton>
        </li>
      {/each}
    </ol>
  {/snippet}

  {#if queue.items.length === 0}
    <p class="dim empty">La file est vide.</p>
  {:else}
    <div class="scroll">
      <TrackMenu find={queueEntry}>
      {#if now.length}
        <h3>En lecture</h3>
        {@render rows(now)}
      {/if}
      <h3>{ps.shuffle ? "Ensuite (ordre aléatoire)" : "À suivre"} <span class="dim">· {next.length}</span></h3>
      {#if next.length}{@render rows(next)}{:else}<p class="dim empty">Plus rien après ce morceau.</p>{/if}
      {#if played.length}
        <details>
          <summary><h3>Déjà joués <span class="dim">· {played.length}</span></h3></summary>
          {@render rows(played)}
        </details>
      {/if}
      </TrackMenu>
    </div>
  {/if}
</aside>

<style>
  .queue {
    width: 320px;
    flex: none;
    display: flex;
    flex-direction: column;
    background: var(--content-bg);
    border: var(--content-border);
    border-radius: var(--side-radius);
    margin-left: max(0px, var(--space-2) - var(--shell-gap));
    min-height: 0;
    background-image: var(--panel-overlay);
    box-shadow: var(--content-shadow);
  }
  header { display: flex; align-items: center; justify-content: space-between; padding: var(--space-4) var(--space-4) 0; }
  h2 { font-size: calc(var(--font-size-base) * 16 / 14); }
  .hint { font-size: calc(var(--font-size-base) * 11 / 14); padding: 0 var(--space-4); }
  .empty { padding: var(--space-4); }
  .scroll { overflow: auto; flex: 1; padding-bottom: var(--space-4); }
  h3 { display: inline-block; font-size: calc(var(--font-size-base) * 11 / 14); text-transform: uppercase; letter-spacing: 0.06em; color: var(--c-text-dim); margin: var(--space-3) var(--space-4) var(--space-1); font-weight: 600; }
  details summary { cursor: pointer; list-style-position: inside; padding-left: var(--space-2); }
  ol { list-style: none; margin: 0; padding: 0 var(--space-2); }
  li { display: flex; align-items: center; gap: var(--space-1); border-radius: var(--radius-s); }
  li:hover { background: var(--surface-2); }
  .current .t { color: var(--on-glass-accent); font-weight: 600; }
  .grip { cursor: grab; display: grid; place-items: center; width: 16px; }
  .row {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: var(--space-3);
    padding: var(--space-2) var(--space-1);
    border: 0;
    background: transparent;
    text-align: left;
    cursor: pointer;
    border-radius: var(--radius-s);
  }
  .meta { flex: 1; min-width: 0; display: flex; flex-direction: column; }
  .a, .d { font-size: calc(var(--font-size-base) * 12 / 14); }
  .d { font-variant-numeric: tabular-nums; }
</style>
