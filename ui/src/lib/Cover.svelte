<script lang="ts">
  import { Music } from "@lucide/svelte";
  import { fileSrc } from "./api";
  import { look } from "./appearance.svelte";
  import GenCover from "./GenCover.svelte";

  /** `fill`: as large as the frame it is in (the frame gives the size and the corners).
   *  `seed`, `title` (`genCover.ts` › `coverArt`): without a picture, or when it cannot be read, a cover is drawn from it. */
  let { path, size = 48, alt = "", fill = false, seed, title = "" }: { path: string | null | undefined; size?: number; alt?: string; fill?: boolean; seed?: string; title?: string } = $props();
  let failed = $state(false);
  $effect(() => { void path; failed = false; });
</script>

<div class="cover" class:fill style:width={fill ? null : `${size}px`} style:height={fill ? null : `${size}px`}>
  {#if path && !failed}
    <img src={fileSrc(path)} {alt} loading="lazy" decoding="async" onerror={() => (failed = true)} />
  {:else if seed && look.genCovers}
    <GenCover {seed} {title} />
  {:else}
    <Music size={fill ? "40%" : Math.round(size * 0.4)} aria-hidden="true" />
  {/if}
</div>

<style>
  .cover {
    flex: none;
    display: grid;
    place-items: center;
    border-radius: var(--radius-s);
    background: var(--surface-2);
    color: var(--c-text-dim);
    overflow: hidden;
  }
  .fill { width: 100%; height: 100%; border-radius: inherit; }
  img { width: 100%; height: 100%; object-fit: cover; display: block; }
</style>
