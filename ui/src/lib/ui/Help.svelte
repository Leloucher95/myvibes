<script lang="ts">
  import { Popover, RadioGroup } from "bits-ui";
  import { Info } from "@lucide/svelte";
  import { HELP, LEVELS, type HelpId, type HelpLevel } from "../help/texts";
  import { help, setHelpLevel } from "../help/store.svelte";

  let { id }: { id: HelpId } = $props();
  const t = $derived(HELP[id]);
</script>

<!-- Mouse hover previews the help without taking the keyboard focus; a click (or Enter) pins it. -->
<Popover.Root>
  <Popover.Trigger class="help-btn" aria-label={`Aide : ${t.title}`} openOnHover openDelay={250} closeDelay={150}>
    <Info size={14} aria-hidden="true" />
  </Popover.Trigger>
  <Popover.Portal>
    <Popover.Content class="help-pop" aria-label={`Aide : ${t.title}`} sideOffset={6} collisionPadding={12}>
      <p class="help-title">{t.title}</p>
      <p class="help-short">{t.short}</p>
      <RadioGroup.Root class="help-levels" orientation="horizontal" aria-label="Niveau d'explication" value={help.level} onValueChange={(v) => setHelpLevel(v as HelpLevel)}>
        {#each LEVELS as l (l.id)}
          <RadioGroup.Item class="help-level" value={l.id}>{l.label}</RadioGroup.Item>
        {/each}
      </RadioGroup.Root>
      <p class="help-text" aria-live="polite">{t[help.level]}</p>
    </Popover.Content>
  </Popover.Portal>
</Popover.Root>

<style>
  :global(.help-btn) {
    display: inline-grid;
    place-items: center;
    width: 24px;
    height: 24px;
    flex: none;
    border: 0;
    border-radius: 50%;
    background: transparent;
    color: var(--c-text-dim);
    cursor: help;
    vertical-align: middle;
    transition: color var(--dur-fast), background var(--dur-fast);
  }
  :global(.help-btn:hover), :global(.help-btn[data-state="open"]) { color: var(--c-text); background: var(--surface-2); }

  :global(.help-pop) {
    z-index: 60;
    width: min(360px, calc(100vw - 2 * var(--space-4)));
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    padding: var(--space-4);
    border: 1px solid var(--c-border);
    border-radius: var(--radius-m);
    background: color-mix(in srgb, var(--c-surface-2) var(--raised), transparent);
    backdrop-filter: var(--backdrop);
    box-shadow: var(--shadow), var(--edge);
    user-select: text;
    animation: help-in var(--dur-fast) cubic-bezier(0.16, 1, 0.3, 1);
  }
  @keyframes -global-help-in {
    from { opacity: 0; transform: translateY(calc(var(--space-1) * -1)); }
  }
  :global(.help-pop p) { margin: 0; }
  :global(.help-title) { font-family: var(--font-display); font-weight: 600; }
  :global(.help-short) { color: var(--c-text-dim); }
  :global(.help-text) { line-height: 1.5; }
  :global(.help-levels) {
    display: flex;
    gap: 2px;
    padding: 2px;
    margin-top: var(--space-1);
    border-radius: var(--radius-s);
    background: var(--surface-2);
    border: 1px solid var(--c-border);
  }
  :global(.help-level) {
    flex: 1;
    min-height: 28px;
    padding: 0 var(--space-2);
    border: 0;
    border-radius: calc(var(--radius-s) - 2px);
    background: transparent;
    color: var(--c-text-dim);
    font-size: calc(var(--font-size-base) * 12 / 14);
    cursor: pointer;
    transition: color var(--dur-fast), background var(--dur-fast);
  }
  :global(.help-level:hover) { color: var(--c-text); }
  :global(.help-level[data-state="checked"]) { background: var(--c-accent); color: var(--c-accent-text); font-weight: 600; }
</style>
