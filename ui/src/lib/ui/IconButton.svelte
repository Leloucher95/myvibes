<script lang="ts">
  import type { Snippet } from "svelte";
  import type { HTMLButtonAttributes } from "svelte/elements";

  // `label` is required: icon-only buttons must have an accessible name.
  let {
    label,
    size = "m",
    active = false,
    children,
    ...rest
  }: { label: string; size?: "s" | "m" | "l"; active?: boolean; children: Snippet } & HTMLButtonAttributes = $props();
</script>

<button class="icon {size}" class:active aria-label={label} title={label} {...rest}>{@render children()}</button>

<style>
  .icon {
    display: inline-grid;
    place-items: center;
    width: var(--hit);
    height: var(--hit);
    border: 0;
    border-radius: 50%;
    background: transparent;
    color: var(--c-text-dim);
    cursor: pointer;
    transition: color var(--dur-fast), background var(--dur-fast);
    flex: none;
  }
  .icon:hover:not(:disabled) { color: var(--c-text); background: var(--surface-2); }
  .icon:disabled { opacity: 0.4; cursor: default; }
  .active { color: var(--on-glass-accent); }
  .s { width: 28px; height: 28px; }
  .l { width: 48px; height: 48px; background: var(--c-text); color: var(--c-bg); }
  .l:hover:not(:disabled) { background: var(--c-text); color: var(--c-bg); transform: scale(1.05); }
</style>
