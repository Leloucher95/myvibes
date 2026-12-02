// Colour arithmetic on theme tokens (hex colours, validated in Rust): WCAG 2.x contrast and sRGB mixing.
// A theme may write a colour with an alpha channel (#rgba, #rrggbbaa): what is read on it then
// depends on what shows through, so contrast is judged on the colour laid over what is behind.

const HEX = /^#(?:[0-9a-f]{3,4}|[0-9a-f]{6}|[0-9a-f]{8})$/i;
export const isHex = (c: string) => HEX.test(c);

/** Opacity (0–1) of a hex colour: 1 unless it has an alpha channel. */
export function alpha(hex: string): number {
  const h = hex.replace("#", "");
  if (h.length === 4) return parseInt(h[3] + h[3], 16) / 255;
  return h.length === 8 ? parseInt(h.slice(6), 16) / 255 : 1;
}

/** Red, green, blue (0–255) of a hex colour; its alpha channel, if any, is left out. */
export function rgb(hex: string): [number, number, number] {
  const h = hex.replace("#", "");
  const full = h.length <= 4 ? [...h.slice(0, 3)].map((c) => c + c).join("") : h.slice(0, 6);
  return [0, 2, 4].map((i) => parseInt(full.slice(i, i + 2), 16)) as [number, number, number];
}

function luminance(hex: string): number {
  const [r, g, b] = rgb(hex)
    .map((c) => c / 255)
    .map((c) => (c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4));
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

export function contrast(a: string, b: string): number {
  const [x, y] = [luminance(a), luminance(b)].sort((p, q) => q - p);
  return (x + 0.05) / (y + 0.05);
}

/** `share` of `a`, the rest of `b`: what `color-mix(in srgb, a share, b)` gives. */
export function mix(a: string, b: string, share: number): string {
  const [x, y] = [rgb(a), rgb(b)];
  return "#" + x.map((c, i) => Math.round(c * share + y[i] * (1 - share)).toString(16).padStart(2, "0")).join("");
}

/** `top`, which may be translucent, as it looks over an opaque colour. */
export const over = (top: string, under: string) => mix(top, under, alpha(top));

/**
 * Contrast of `text` on a stack of layers, the first right under the text. Translucent layers let
 * the next one through; if the last one is translucent too, anything may be behind it, and the
 * worse of white and black counts.
 */
export function contrastThrough(text: string, layers: string[]): number {
  const behind = alpha(layers[layers.length - 1]) < 1 ? ["#ffffff", "#000000"] : ["#000000"];
  return Math.min(
    ...behind.map((back) => {
      const ground = layers.reduceRight((under, layer) => over(layer, under), back);
      return contrast(over(text, ground), ground);
    }),
  );
}
