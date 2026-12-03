<script lang="ts">
  import { resolveLook } from "./universe";
  import type { Theme } from "./appearance.svelte";

  // A theme as it is composed: the same grid, the same panels and the same materials as the
  // immersive mode (tokens/universes.css), drawn with a smaller `--u` and with bars for the text.
  // `null` is the built-in default.
  let { theme }: { theme: Pick<Theme, "tokens" | "look" | "background"> | null } = $props();

  const RADII: [string, number][] = [["radius-s", 6], ["radius-m", 10], ["radius-l", 16]];
  const universe = $derived(resolveLook(theme?.look));
  const style = $derived.by(() => {
    const t = theme?.tokens ?? {};
    // Colours and transparency as the theme gives them (validated in Rust); sizes brought to scale.
    const own = Object.entries(t).filter(([k]) => k.startsWith("c-") || k === "surface-opacity" || k === "glass");
    const radii = RADII.map(([k, d]) => [k, `calc(var(--u) * ${(Number.isFinite(parseFloat(t[k])) ? parseFloat(t[k]) : d) * 1.5})`]);
    const tint = theme?.background.type === "generated" && theme.background.src !== "none" ? [["scene", theme.background.tint ?? t["c-accent"] ?? "transparent"]] : [];
    const shadow = t.shadow === "none" ? [["shadow", "none"]] : [];
    return [...own, ...radii, ...tint, ...shadow].map(([k, v]) => `--${k}:${v}`).join(";");
  });
</script>

<span class="frame"><span class="thumb" class:tokens-default={!theme} data-universe={universe.universe} data-material={universe.material} {style} aria-hidden="true">
  <span class="u-zones" data-left="1" data-right="1">
    <span class="u-list">
      <span class="queue">{#each [72, 58, 80, 64, 70, 52] as w, i (i)}<i class="row u-row" class:current={i === 0} style:--w="{w}%"></i>{/each}</span>
    </span>
    <span class="u-center">
      <i class="u-plate"></i>
      <span class="u-stage">
        <i class="u-cover"><i class="art"></i></i>
        <span class="u-meta"><i class="line title"></i><i class="line"></i></span>
      </span>
      <i class="u-viz"></i>
      <span class="u-deck"><i class="u-reel"></i><i class="play"></i><i class="seek"></i><i class="u-reel"></i></span>
    </span>
    <span class="u-lyrics">
      {#each [78, 62, 84, 70, 56] as w, i (i)}<i class="lyric" class:on={i === 2} style:--w="{w}%"></i>{/each}
    </span>
  </span>
</span></span>

<style>
  /* The preview is the composition at the width it is given: `--u` is a share of this frame. */
  .frame { display: block; container-type: inline-size; }
  /* `.thumb` computes the derived tokens again from the theme's colours (tokens.css, universes.css). */
  .thumb {
    --u: calc(100cqw / 1280);
    --zl: 23%;
    --zr: 26%;
    --p: 0.4;
    /* The floors AA computes for the theme in use are not this theme's: fixed ones, for the look only. */
    --glass-floor: 0;
    --glass-floor-2: 0;
    --glass-floor-bare: 0.4;
    --glass-floor-quiet: 0.5;
    --cover-tint: var(--c-accent);
    --shadow: 0 calc(var(--u) * 10) calc(var(--u) * 30) color-mix(in srgb, var(--c-bg) 70%, transparent);
    display: flex;
    width: 100%;
    aspect-ratio: 16 / 10;
    padding: var(--imm-pad);
    overflow: hidden;
    border-radius: var(--radius-m);
    font-size: calc(var(--u) * 14);
    color: var(--c-text);
    background-color: var(--c-bg);
    background-image: var(--bg-wash), radial-gradient(90% 80% at 75% 15%, color-mix(in srgb, var(--scene, transparent) 28%, transparent), transparent 75%);
  }
  .thumb > :global(.u-zones) { flex: 1; }
  .thumb :global(.u-zones *) { display: block; }
  .thumb :global(.u-center) { display: contents; }
  .thumb :global(.u-plate) { display: var(--plate-display); }
  .thumb :global(.u-stage), .thumb :global(.u-deck) { display: flex; }
  .thumb :global(.u-reel) { display: var(--reels); }
  .thumb :global(.u-list), .thumb :global(.u-lyrics) { padding: calc(var(--u) * 14) calc(var(--u) * 12); overflow: hidden; }
  .thumb :global(.u-lyrics) { display: grid; align-content: center; gap: 0.9em; justify-items: var(--lyrics-align); }
  .thumb :global(.u-viz) {
    opacity: 0.55;
    background-image: repeating-linear-gradient(90deg, var(--accent-live) 0 1px, transparent 1px 3px);
    mask: linear-gradient(to top, var(--c-text), transparent); /* a mask: only its opacity counts */
  }
  .queue {
    display: grid;
    grid-template-columns: var(--queue-cols);
    grid-template-rows: var(--queue-rows);
    grid-auto-flow: var(--queue-flow);
    grid-auto-columns: var(--queue-auto-cols);
    gap: max(var(--queue-gap), 0.5em);
    height: 100%;
    align-content: start;
  }
  .row {
    min-height: 1.5em;
    padding: 0.5em;
    border: solid var(--c-border);
    border-width: var(--row-border);
    border-radius: var(--row-radius);
    background: var(--row-bg);
    color: var(--row-ink, var(--c-text));
  }
  .row::before { content: ""; display: block; width: var(--w); height: 0.45em; border-radius: var(--radius-pill); background: currentColor; opacity: 0.6; }
  .row.current { background: var(--row-current-bg); box-shadow: var(--row-current-shadow); color: var(--row-current-ink, var(--c-accent)); }
  .row.current::before { opacity: 1; }
  .art { width: 100%; height: 100%; border-radius: inherit; background: linear-gradient(140deg, var(--c-accent), color-mix(in srgb, var(--c-accent) 45%, var(--c-text))); }
  .line { inline-size: 5em; max-inline-size: 100%; block-size: 0.5em; border-radius: var(--radius-pill); background: currentColor; opacity: 0.6; }
  .line.title { inline-size: 8em; block-size: 0.95em; opacity: 1; margin-block-end: 0.5em; }
  .thumb :global(.u-meta) { flex: none; }
  .play { flex: none; width: 2.2em; aspect-ratio: 1; border-radius: 50%; background: var(--c-text); }
  .seek { flex: 1; height: 0.4em; border-radius: var(--radius-pill); background: linear-gradient(90deg, var(--seek-fill) 40%, var(--c-border) 40%); }
  .lyric { width: var(--w); height: 0.6em; border-radius: var(--radius-pill); background: var(--c-text-dim); opacity: 0.75; }
  .lyric.on { height: 0.8em; opacity: 1; background: var(--lyrics-on-ink, var(--c-text)); box-shadow: 0 0 0 0.35em var(--lyrics-on-bg, transparent); }
</style>
