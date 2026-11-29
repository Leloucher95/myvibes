<script lang="ts">
  import { Music } from "@lucide/svelte";
  import { fileSrc } from "./api";

  let { path, size = 48, alt = "" }: { path: string | null | undefined; size?: number; alt?: string } = $props();
  let failed = $state(false);
  $effect(() => { void path; failed = false; });
</script>

<div class="cover" style:width="{size}px" style:height="{size}px">
  {#if path && !failed}
    <img src={fileSrc(path)} {alt} loading="lazy" decoding="async" onerror={() => (failed = true)} />
  {:else}
    <Music size={Math.round(size * 0.4)} aria-hidden="true" />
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
  img { width: 100%; height: 100%; object-fit: cover; display: block; }
</style>
