<script lang="ts">
  import { Select } from "bits-ui";
  import { Check, ChevronsUpDown } from "@lucide/svelte";

  // House dropdown: the native <select> list is drawn by Windows and ignores the theme.
  let {
    value = $bindable(""),
    options,
    label,
    placeholder = "",
    onchange,
    id,
    title,
    disabled = false,
  }: {
    value?: string;
    options: { value: string; label: string }[];
    /** Accessible name when no visible <label> points at `id`. */
    label?: string;
    placeholder?: string;
    onchange?: (value: string) => void;
    id?: string;
    title?: string;
    disabled?: boolean;
  } = $props();

  const current = $derived(options.find((o) => o.value === value)?.label);

  // bits-ui reads "" as "nothing selected": an option whose value is "" gets a stand-in.
  const NONE = "__none__";
  const enc = (v: string) => (v === "" && options.some((o) => o.value === "") ? NONE : v);
  const items = $derived(options.map((o) => ({ value: enc(o.value), label: o.label })));

  function pick(v: string) {
    value = v === NONE ? "" : v;
    onchange?.(value);
  }
</script>

<Select.Root type="single" bind:value={() => enc(value), pick} {items} {disabled}>
  <Select.Trigger class="sel" aria-label={label} {id} {title}>
    <span class="sel-value" class:sel-placeholder={current === undefined}>{current ?? placeholder}</span>
    <ChevronsUpDown size={14} aria-hidden="true" />
  </Select.Trigger>
  <Select.Portal>
    <Select.Content class="sel-pop" sideOffset={6} align="start">
      <Select.Viewport>
        {#each items as o, i (i)}
          <Select.Item class="sel-item" value={o.value} label={o.label}>
            {#snippet children({ selected })}
              <span class="sel-value">{o.label}</span>
              {#if selected}<Check size={14} aria-hidden="true" />{/if}
            {/snippet}
          </Select.Item>
        {/each}
      </Select.Viewport>
    </Select.Content>
  </Select.Portal>
</Select.Root>

<style>
  :global(.sel) {
    display: inline-flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-3);
    min-height: var(--hit);
    min-width: 0;
    max-width: 100%;
    padding: 0 var(--space-2) 0 var(--space-3);
    border: 1px solid var(--c-border);
    border-radius: var(--radius-s);
    background: var(--surface-2);
    box-shadow: var(--edge);
    cursor: pointer;
    text-align: left;
    transition: border-color var(--dur-fast), background var(--dur-fast);
  }
  :global(.sel > svg) { flex: none; color: var(--c-text-dim); transition: color var(--dur-fast); }
  :global(.sel:hover:not(:disabled)), :global(.sel[data-state="open"]) { border-color: var(--c-accent); }
  :global(.sel:hover:not(:disabled) > svg), :global(.sel[data-state="open"] > svg) { color: var(--c-text); }
  :global(.sel:disabled) { opacity: 0.5; cursor: default; }
  :global(.sel-value) { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  :global(.sel-placeholder) { color: var(--c-text-dim); }

  :global(.sel-pop) {
    z-index: 60;
    min-width: var(--bits-select-anchor-width);
    max-width: min(400px, calc(100vw - 2 * var(--space-4))); /* over 400 px a surface may not use backdrop-filter */
    max-height: min(320px, var(--bits-select-content-available-height));
    overflow: auto;
    padding: var(--space-1);
    border: 1px solid var(--c-border);
    border-radius: var(--radius-m);
    background: color-mix(in srgb, var(--c-surface-2) var(--raised), transparent);
    backdrop-filter: var(--backdrop);
    box-shadow: var(--shadow), var(--edge);
    transform-origin: var(--bits-select-content-transform-origin);
    animation: sel-in var(--dur-fast) cubic-bezier(0.16, 1, 0.3, 1);
  }
  @keyframes -global-sel-in {
    from { opacity: 0; transform: translateY(calc(var(--space-1) * -1)) scale(0.98); }
  }
  :global(.sel-item) {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-4);
    min-height: var(--hit);
    padding: 0 var(--space-3);
    border-radius: var(--radius-s);
    cursor: pointer;
    outline: none;
  }
  :global(.sel-item > svg) { flex: none; color: var(--on-glass-accent); }
  :global(.sel-item[data-highlighted]) { background: var(--c-accent); color: var(--c-accent-text); }
  :global(.sel-item[data-highlighted] > svg) { color: inherit; }
</style>
