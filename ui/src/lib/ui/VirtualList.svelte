<script lang="ts" generics="T">
  import type { Snippet } from "svelte";

  // Renders only the visible rows: 50 000 tracks stay as fast as 50.
  let {
    items,
    rowHeight = 48,
    overscan = 8,
    row,
    label,
  }: { items: T[]; rowHeight?: number; overscan?: number; row: Snippet<[T, number]>; label: string } = $props();

  let scrollTop = $state(0);
  let height = $state(600);
  let viewport: HTMLDivElement;

  /** Scrolls just enough to show row `i` (keyboard navigation). */
  export function scrollToIndex(i: number) {
    const top = i * rowHeight;
    if (top < viewport.scrollTop) viewport.scrollTop = top;
    else if (top + rowHeight > viewport.scrollTop + height) viewport.scrollTop = top + rowHeight - height;
  }

  const start = $derived(Math.max(0, Math.floor(scrollTop / rowHeight) - overscan));
  const end = $derived(Math.min(items.length, Math.ceil((scrollTop + height) / rowHeight) + overscan));
  const visible = $derived(items.slice(start, end));
</script>

<div class="viewport" bind:this={viewport} role="list" aria-label={label} bind:clientHeight={height} onscroll={(e) => (scrollTop = e.currentTarget.scrollTop)}>
  <div class="spacer" style:height="{items.length * rowHeight}px">
    <div class="window" style:transform="translateY({start * rowHeight}px)">
      {#each visible as item, i (start + i)}
        <div class="row" role="listitem" style:height="{rowHeight}px">{@render row(item, start + i)}</div>
      {/each}
    </div>
  </div>
</div>

<style>
  .viewport { height: 100%; overflow-y: auto; contain: strict; }
  .spacer { position: relative; }
  .window { position: absolute; inset: 0 0 auto 0; will-change: transform; }
</style>
