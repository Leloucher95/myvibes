<script lang="ts">
  import { genCover } from "./genCover";

  // A cover drawn for a track that has none (tokens/gencover.css). Decorative: the title next to it
  // already says what it is. Computed on each display, never written anywhere.
  let { seed, title = "" }: { seed: string; title?: string } = $props();
  const c = $derived(genCover(seed, title));
</script>

<div class="gc gc-{c.kind}" aria-hidden="true" style:--art-a="var(--art-{c.a})" style:--art-b="var(--art-{c.b})">
  {#if c.word}<span class="w" style:--len={c.word.length}>{c.word}</span>{/if}
</div>
