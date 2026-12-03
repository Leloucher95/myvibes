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

  // bits-ui also writes the value when it snaps an outside value to `step` (a playback position
  // of 12.34 s, for instance). Only a real pointer or keyboard interaction is user input; both
  // end with a commit, which closes the interaction.
  let active = false;
  // The keys bits-ui handles (each one commits right away).
  const MOVE_KEYS = /^(Arrow(Left|Right|Up|Down)|Home|End|PageUp|PageDown)$/;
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
  onpointerdown={() => (active = true)}
  onValueChange={(v) => active && oninput?.(v)}
  onValueCommit={(v) => {
    active = false;
    oncommit?.(v);
  }}
>
  <span class="track"><Slider.Range class="range" /></span>
  <!-- On the thumb, this handler runs before bits-ui's own one, which changes the value. -->
  <Slider.Thumb
    index={0}
    class="thumb"
    aria-label={label}
    aria-valuetext={valueText}
    onkeydown={(e: KeyboardEvent) => (active = MOVE_KEYS.test(e.key))}
  />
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
  :global(.slider .range) { position: absolute; height: 100%; background: var(--slider-fill, var(--c-text)); }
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
