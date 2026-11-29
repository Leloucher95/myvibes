import type { ColorMode } from "./settings";

/** `n` values out of `v`, each the one of largest magnitude in its bucket (peaks stay visible). */
export function resample(v: number[], n: number): number[] {
  if (n >= v.length) return [...v];
  const out: number[] = [];
  for (let i = 0; i < n; i++) {
    const from = Math.floor((i * v.length) / n);
    const to = Math.max(from + 1, Math.floor(((i + 1) * v.length) / n));
    let best = v[from];
    for (let j = from + 1; j < to; j++) if (Math.abs(v[j]) > Math.abs(best)) best = v[j];
    out.push(best);
  }
  return out;
}

/** Moves `prev` towards `next`: reactivity 1 follows every frame, 0 glides. */
export function ease(prev: number[], next: number[], reactivity: number): number[] {
  const k = 0.15 + 0.85 * Math.max(0, Math.min(1, reactivity));
  return next.map((v, i) => (prev[i] === undefined ? v : prev[i] + (v - prev[i]) * k));
}

/** Needle angle in radians from the vertical: −0.87 at rest, +0.87 at full scale. */
export function needle(level: number): number {
  return (Math.max(0, Math.min(1, level)) - 0.5) * 2 * 0.87;
}

const channels = (hex: string) => [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16) || 0);

export function mixHex(a: string, b: string, t: number): string {
  const [x, y] = [channels(a), channels(b)];
  return "#" + x.map((c, i) => Math.round(c + (y[i] - c) * t).toString(16).padStart(2, "0")).join("");
}

/** Colour of element `i` out of `n`, for the colour mode the user chose. */
export function colorAt(mode: ColorMode, i: number, n: number, o: { accent: string; a: string; b: string }): string {
  if (mode === "theme") return o.accent;
  const t = n > 1 ? i / (n - 1) : 0;
  // Hues are computed from the position (violet for the lows to red for the highs), not picked by hand.
  return mode === "duo" ? mixHex(o.a, o.b, t) : `hsl(${Math.round(260 - 260 * t)} 80% 60%)`;
}
