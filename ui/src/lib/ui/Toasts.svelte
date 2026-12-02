<script lang="ts">
  import { X } from "@lucide/svelte";
  import { toasts, dismiss } from "../toast.svelte";
</script>

<div class="toasts" role="status" aria-live="polite">
  {#each toasts as t (t.id)}
    <div class="toast {t.kind}">
      <span>{t.text}</span>
      <button aria-label="Fermer la notification" onclick={() => dismiss(t.id)}><X size={14} /></button>
    </div>
  {/each}
</div>

<style>
  .toasts {
    position: fixed;
    right: var(--space-4);
    bottom: calc(var(--playerbar-h) + var(--space-3));
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    z-index: 100;
    max-width: min(400px, calc(100vw - 2 * var(--space-4))); /* over 400 px a surface may not use backdrop-filter */
  }
  .toast {
    display: flex;
    align-items: flex-start;
    gap: var(--space-3);
    padding: var(--space-3) var(--space-4);
    border-radius: var(--radius-m);
    background: color-mix(in srgb, var(--c-surface-2) var(--raised), transparent);
    backdrop-filter: var(--backdrop);
    border: 1px solid var(--c-border);
    box-shadow: var(--shadow), var(--edge);
    user-select: text;
  }
  .error { border-color: var(--c-danger); }
  .success { border-color: var(--c-success); }
  span { flex: 1; }
  button { border: 0; background: transparent; cursor: pointer; color: var(--c-text-dim); padding: 2px; }
</style>
