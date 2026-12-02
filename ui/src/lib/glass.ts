// Glass without `backdrop-filter` on large surfaces: one small blurred copy of the background is
// shown behind the panels (Background.svelte), cut to their outlines. This file holds the arithmetic:
// how opaque a panel must stay for its text to pass AA, the outline of the panels, the size and
// blur of the copy.

import { alpha, contrast, isHex, mix, over } from "./color";

export { mix };

/** Width of the blurred copy, in pixels: it is stretched over the window, which smooths it further. */
export const FROST_WIDTH = 160;
/** How often the copy is redrawn while the background moves, in milliseconds. */
export const FROST_PERIOD = 100;

// `share` of `top` over `under`: as `color-mix(in srgb, top share, transparent)` over `under`. A
// colour written with an alpha channel covers that much less.
const lay = (top: string, under: string, share: number) => mix(top, under, share * alpha(top));

/** Share of the theme's background colour over the picture: the scrim, plus the veil of the copy. */
export const totalVeil = (scrim: number, veil: number) => 1 - (1 - scrim) * (1 - veil);

/**
 * The lowest opacity of a panel's tint that keeps `text` at 4.5:1, whatever the background shows.
 * `veil` is the share of `bg` already laid over the picture. White and black are the two extremes:
 * every other colour gives a luminance in between.
 */
export function glassFloor({ surface, text, bg, veil }: { surface: string; text: string; bg: string; veil: number }): number {
  if (![surface, text, bg].every(isHex)) return 1;
  const behind = ["#ffffff", "#000000"].map((shows) => lay(bg, shows, veil));
  const reads = (panel: string) => contrast(over(text, panel), panel) >= 4.5;
  for (let percent = 0; percent < 100; percent++) {
    if (behind.every((b) => reads(lay(surface, b, percent / 100)))) return percent / 100;
  }
  return 1;
}

/** The two extremes a panel can look like: its tint at `opacity`, white then black showing through. */
export function glassPanels({ surface, bg, veil, opacity }: { surface: string; bg: string; veil: number; opacity: number }): string[] {
  return ["#ffffff", "#000000"].map((shows) => lay(surface, lay(bg, shows, veil), opacity));
}

/**
 * `color` as it can be written on those panels: unchanged when it already reaches 4.5:1 on each of
 * them, otherwise moved towards the text colour by the smallest step of 5 % that does.
 */
export function readableOn(color: string, text: string, panels: string[]): string {
  if (!isHex(color) || !isHex(text) || !panels.every(isHex)) return text;
  const reads = (c: string) => panels.every((p) => contrast(over(c, p), p) >= 4.5);
  if (reads(color)) return color;
  for (let share = 5; share < 100; share += 5) {
    const c = mix(text, color, share / 100);
    if (reads(c)) return c;
  }
  return text;
}

export interface FrostRect {
  x: number;
  y: number;
  w: number;
  h: number;
  /** Corner radii: top-left, top-right, bottom-right, bottom-left. */
  r: [number, number, number, number];
}

/** SVG path of the panels (window coordinates), for `clip-path: path(…)`. */
export function frostPath(rects: FrostRect[]): string {
  const n = (v: number) => Math.round(v) || 0;
  return rects
    .filter((p) => p.w >= 1 && p.h >= 1)
    .map(({ x, y, w, h, r }) => {
      const [tl, tr, br, bl] = r.map((v) => Math.max(0, Math.min(v, w / 2, h / 2)));
      const arc = (radius: number, dx: number, dy: number) => (radius ? `a${n(radius)},${n(radius)} 0 0 1 ${n(dx)},${n(dy)}` : "");
      return (
        `M${n(x + tl)},${n(y)}h${n(w - tl - tr)}${arc(tr, tr, tr)}v${n(h - tr - br)}${arc(br, -br, br)}` +
        `h${n(-(w - br - bl))}${arc(bl, -bl, -bl)}v${n(-(h - bl - tl))}${arc(tl, tl, -tl)}z`
      );
    })
    .join("");
}

/** Pixel size of the copy for a window: fixed width, same proportions. */
export function frostSize(width: number, height: number): [number, number] {
  return [FROST_WIDTH, width > 0 ? Math.max(1, Math.round((FROST_WIDTH * height) / width)) : 1];
}

/** Blur to draw the copy with, in its own pixels, for a theme blur given in window pixels. */
export function frostBlur(blurPx: number, windowWidth: number, gain: number): number {
  return windowWidth > 0 ? (blurPx * gain * FROST_WIDTH) / windowWidth : 0;
}

/** Where to draw a picture so that it covers the frame (as `object-fit: cover`), `pad` wider on each side. */
export function coverFit(sourceW: number, sourceH: number, w: number, h: number, pad: number): { x: number; y: number; w: number; h: number } | null {
  if (sourceW <= 0 || sourceH <= 0) return null;
  const scale = Math.max(w / sourceW, h / sourceH);
  const grow = 1 + (2 * pad) / (sourceW * scale);
  const [dw, dh] = [sourceW * scale * grow, sourceH * scale * grow];
  return { x: (w - dw) / 2, y: (h - dh) / 2, w: dw, h: dh };
}
