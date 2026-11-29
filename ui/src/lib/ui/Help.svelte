<script lang="ts">
  import { Popover, RadioGroup } from "bits-ui";
  import { Info } from "@lucide/svelte";
  import { HELP, LEVELS, type HelpId, type HelpLevel } from "../help/texts";
  import { help, setHelpLevel } from "../help/store.svelte";

  let { id }: { id: HelpId } = $props();
  const t = $derived(HELP[id]);

  let open = $state(false);
  let pinned = false; // opened by click or keyboard: stays until dismissed
  let over = false; // the mouse is on the button or on the bubble
  let timer: ReturnType<typeof setTimeout> | undefined;
  const HOVER_DELAY = 250; // long enough not to open while the pointer only passes over

  // Mouse hover previews the help; touch and keyboard use the click.
  function hover(e: PointerEvent, inside: boolean) {
    if (e.pointerType !== "mouse") return;
    over = inside;
    clearTimeout(timer);
    if (!pinned) timer = setTimeout(() => (open = over), HOVER_DELAY);
  }

  function toggle(next: boolean) {
    clearTimeout(timer);
    // A click on a bubble that hover opened pins it instead of closing it.
    if (!next && !pinned && over) return void (pinned = true);
    open = pinned = next;
  }

  function dismiss() {
    clearTimeout(timer);
    open = pinned = false;
  }
</script>

<Popover.Root bind:open={() => open, toggle}>
  <Popover.Trigger class="help-btn" aria-label={`Aide : ${t.title}`} onpointerenter={(e) => hover(e, true)} onpointerleave={(e) => hover(e, false)}>
    <Info size={14} aria-hidden="true" />
  </Popover.Trigger>
  <Popover.Portal>
    <Popover.Content class="help-pop" sideOffset={6} collisionPadding={12} onEscapeKeydown={dismiss} onInteractOutside={dismiss} onpointerenter={(e) => hover(e, true)} onpointerleave={(e) => hover(e, false)}>
      <p class="help-title">{t.title}</p>
      <p class="help-short">{t.short}</p>
      <RadioGroup.Root class="help-levels" orientation="horizontal" aria-label="Niveau d'explication" value={help.level} onValueChange={(v) => setHelpLevel(v as HelpLevel)}>
        {#each LEVELS as l (l.id)}
          <RadioGroup.Item class="help-level" value={l.id}>{l.label}</RadioGroup.Item>
        {/each}
      </RadioGroup.Root>
      <p class="help-text">{t[help.level]}</p>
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
    font-size: 12px;
    cursor: pointer;
    transition: color var(--dur-fast), background var(--dur-fast);
  }
  :global(.help-level:hover) { color: var(--c-text); }
  :global(.help-level[data-state="checked"]) { background: var(--c-accent); color: var(--c-accent-text); font-weight: 600; }
</style>
