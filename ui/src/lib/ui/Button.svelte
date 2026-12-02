<script lang="ts">
  import type { Snippet } from "svelte";
  import type { HTMLButtonAttributes } from "svelte/elements";

  let {
    variant = "default",
    children,
    ...rest
  }: { variant?: "default" | "primary" | "ghost" | "danger"; children: Snippet } & HTMLButtonAttributes = $props();
</script>

<button class="btn {variant}" {...rest}>{@render children()}</button>

<style>
  .btn {
    display: inline-flex;
    align-items: center;
    gap: var(--space-2);
    min-height: var(--hit);
    padding: 0 var(--space-4);
    border-radius: var(--radius-s);
    border: 1px solid var(--c-border);
    background: var(--surface-2);
    box-shadow: var(--edge);
    cursor: pointer;
    transition: background var(--dur-fast), border-color var(--dur-fast);
    white-space: nowrap;
  }
  .btn:hover:not(:disabled) { border-color: var(--c-accent); }
  .btn:disabled { opacity: 0.5; cursor: default; }
  .btn[aria-pressed="true"] { border-color: var(--c-accent); color: var(--on-glass-accent); }
  .primary { background: var(--c-accent); color: var(--c-accent-text); border-color: var(--c-accent); font-weight: 600; }
  .primary:hover:not(:disabled) { filter: brightness(1.1); }
  .ghost { background: transparent; border-color: transparent; box-shadow: none; }
  .ghost:hover:not(:disabled) { background: var(--surface-2); border-color: transparent; }
  .danger { color: var(--on-glass-danger); }
</style>
