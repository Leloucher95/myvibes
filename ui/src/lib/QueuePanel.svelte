<script lang="ts">
  import { X, GripVertical } from "@lucide/svelte";
  import IconButton from "./ui/IconButton.svelte";
  import Cover from "./Cover.svelte";
  import { player } from "./api";
  import { queue } from "./player.svelte";
  import { formatTime } from "./format";
  import { ui } from "./uiState.svelte";

  let dragFrom = $state<number | null>(null);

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

<aside class="queue" aria-label="File d'attente">
  <header>
    <h2>File d'attente</h2>
    <IconButton label="Fermer la file d'attente" onclick={() => (ui.queueOpen = false)}><X size={16} /></IconButton>
  </header>
  <p class="hint dim">Entrée : lire · Alt+↑/↓ : déplacer · Suppr : retirer</p>
  {#if queue.items.length === 0}
    <p class="dim empty">La file est vide.</p>
  {:else}
    <ol>
      {#each queue.items as item, i (i + item.path)}
        <li
          class:current={i === queue.index}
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
            <Cover path={item.cover} size={36} />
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
  {/if}
</aside>

<style>
  .queue {
    width: 320px;
    flex: none;
    display: flex;
    flex-direction: column;
    background: var(--surface);
    border-top-left-radius: var(--radius-l);
    margin-left: var(--space-2);
    min-height: 0;
    backdrop-filter: blur(var(--blur));
  }
  header { display: flex; align-items: center; justify-content: space-between; padding: var(--space-4) var(--space-4) 0; }
  h2 { font-size: 16px; }
  .hint { font-size: 11px; padding: 0 var(--space-4); }
  .empty { padding: var(--space-4); }
  ol { list-style: none; margin: 0; padding: 0 var(--space-2) var(--space-4); overflow: auto; }
  li { display: flex; align-items: center; gap: var(--space-1); border-radius: var(--radius-s); }
  li:hover { background: var(--surface-2); }
  .current .t { color: var(--c-accent); font-weight: 600; }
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
  .a, .d { font-size: 12px; }
  .d { font-variant-numeric: tabular-nums; }
</style>
