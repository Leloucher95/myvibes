<script lang="ts">
  import { Dialog } from "bits-ui";
  import type { Snippet } from "svelte";

  let {
    open = $bindable(false),
    title,
    description,
    children,
    width = 460,
  }: { open: boolean; title: string; description?: string; children: Snippet; width?: number } = $props();
</script>

<Dialog.Root bind:open>
  <Dialog.Portal>
    <Dialog.Overlay class="modal-overlay" />
    <Dialog.Content class="modal" style="width: min({width}px, calc(100vw - 48px))">
      <Dialog.Title class="modal-title">{title}</Dialog.Title>
      {#if description}<Dialog.Description class="modal-desc">{description}</Dialog.Description>{/if}
      {@render children()}
    </Dialog.Content>
  </Dialog.Portal>
</Dialog.Root>

<style>
  :global(.modal-overlay) { position: fixed; inset: 0; background: rgb(0 0 0 / 0.55); z-index: 50; }
  :global(.modal) {
    position: fixed;
    left: 50%;
    top: 50%;
    transform: translate(-50%, -50%);
    max-height: calc(100vh - 64px);
    overflow: auto;
    z-index: 51;
    background: color-mix(in srgb, var(--c-surface) var(--raised), transparent);
    backdrop-filter: var(--backdrop);
    border: 1px solid var(--c-border);
    border-radius: var(--radius-l);
    box-shadow: var(--shadow), var(--edge);
    padding: var(--space-5);
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
  }
  :global(.modal-title) { font-family: var(--font-display); font-size: calc(var(--font-size-base) * 18 / 14); font-weight: 600; margin: 0; }
  :global(.modal-desc) { color: var(--c-text-dim); margin: 0; }
</style>
