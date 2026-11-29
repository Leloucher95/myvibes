<script lang="ts">
  import { Slider } from "bits-ui";

  let {
    value,
    min = 0,
    max = 1,
    step = 0.01,
    label,
    valueText,
    disabled = false,
    oninput,
    oncommit,
  }: {
    value: number;
    min?: number;
    max?: number;
    step?: number;
    label: string;
    valueText?: string;
    disabled?: boolean;
    oninput?: (v: number) => void;
    oncommit?: (v: number) => void;
  } = $props();
</script>

<Slider.Root
  type="single"
  class="slider"
  {value}
  {min}
  {max}
  {step}
  {disabled}
  aria-label={label}
  onValueChange={(v) => oninput?.(v)}
  onValueCommit={(v) => oncommit?.(v)}
>
  <span class="track"><Slider.Range class="range" /></span>
  <Slider.Thumb index={0} class="thumb" aria-label={label} aria-valuetext={valueText} />
</Slider.Root>

<style>
  :global(.slider) {
    position: relative;
    display: flex;
    align-items: center;
    width: 100%;
    height: 20px;
    touch-action: none;
    cursor: pointer;
  }
  :global(.slider[data-disabled]) { opacity: 0.4; cursor: default; }
  .track { position: relative; flex: 1; height: 4px; border-radius: 4px; background: var(--c-border); overflow: hidden; }
  :global(.slider .range) { position: absolute; height: 100%; background: var(--c-text); }
  :global(.slider:hover .range) { background: var(--c-accent); }
  :global(.slider .thumb) {
    display: block;
    width: 12px;
    height: 12px;
    border-radius: 50%;
    background: var(--c-text);
    opacity: 0;
    transition: opacity var(--dur-fast);
  }
  :global(.slider:hover .thumb), :global(.slider .thumb:focus-visible) { opacity: 1; }
</style>
