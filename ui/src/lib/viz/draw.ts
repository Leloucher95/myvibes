import type { Frame } from "./analysis";
import { colorAt, needle } from "./math";
import { DETAIL, type ColorMode, type Detail, type VizStyle } from "./settings";

/** Everything a renderer needs besides the frame. Colours come from the theme tokens or the user's settings. */
export interface DrawOpts {
  style: VizStyle;
  intensity: number;
  speed: number;
  size: number;
  detail: Detail;
  colors: ColorMode;
  accent: string;
  dim: string;
  text: string;
  /** Overload zone of the meter (theme's danger colour); the accent when absent. */
  danger?: string;
  font?: string;
  a: string;
  b: string;
}

/** What a renderer remembers between frames. Nothing here moves without a new frame. */
export interface DrawState {
  t: number;
  peaks: number[];
  parts: { x: number; y: number; vx: number; vy: number; life: number }[];
  /** Older band snapshots (holographic echo). */
  hist: number[][];
}

export const newState = (): DrawState => ({ t: 0, peaks: [], parts: [], hist: [] });

type Ctx = CanvasRenderingContext2D;
type Style = (ctx: Ctx, f: Frame, w: number, h: number, o: DrawOpts, st: DrawState) => void;

const TAU = Math.PI * 2;
const amp = (v: number, o: DrawOpts) => Math.min(1, v * o.intensity);

/** One stroke/fill style across the width: a plain colour, or a gradient for the multi-colour modes. */
function across(ctx: Ctx, w: number, o: DrawOpts): string | CanvasGradient {
  if (o.colors === "theme") return o.accent;
  const g = ctx.createLinearGradient(0, 0, w, 0);
  for (let i = 0; i < 6; i++) g.addColorStop(i / 5, colorAt(o.colors, i, 6, o));
  return g;
}

/** Smooth open curve through the band tops. */
function curve(ctx: Ctx, values: number[], x0: number, width: number, base: number, height: number) {
  const n = values.length;
  const x = (i: number) => x0 + (n > 1 ? (i / (n - 1)) * width : width / 2);
  const y = (i: number) => base - values[i] * height;
  ctx.moveTo(x(0), y(0));
  for (let i = 1; i < n; i++) ctx.quadraticCurveTo(x(i - 1), y(i - 1), (x(i - 1) + x(i)) / 2, (y(i - 1) + y(i)) / 2);
  ctx.lineTo(x(n - 1), y(n - 1));
}

const bars: Style = (ctx, f, w, h, o, st) => {
  const n = f.bands.length;
  const gap = Math.max(1, Math.round(w / n / 5));
  const bw = (w - gap * (n - 1)) / n;
  f.bands.forEach((raw, i) => {
    const v = amp(raw, o);
    st.peaks[i] = Math.max(v, (st.peaks[i] ?? 0) - 0.012 * o.speed);
    ctx.fillStyle = colorAt(o.colors, i, n, o);
    const bh = Math.max(2, v * h);
    ctx.fillRect(i * (bw + gap), h - bh, bw, bh);
  });
  ctx.fillStyle = o.dim;
  for (let i = 0; i < n; i++) ctx.fillRect(i * (bw + gap), h - Math.max(2, st.peaks[i] * h) - 3, bw, 2);
};

const wave: Style = (ctx, f, w, h, o) => {
  const n = f.wave.length;
  ctx.globalAlpha = 0.25;
  ctx.fillStyle = o.dim;
  ctx.fillRect(0, h / 2, w, 1);
  ctx.globalAlpha = 1;
  ctx.beginPath();
  f.wave.forEach((v, i) => {
    const x = (i / (n - 1)) * w;
    const y = h / 2 - Math.max(-1, Math.min(1, v * o.intensity)) * (h / 2 - 2);
    if (i) ctx.lineTo(x, y);
    else ctx.moveTo(x, y);
  });
  ctx.lineJoin = "round";
  ctx.lineWidth = 1.5 + f.level * 2.5;
  ctx.strokeStyle = across(ctx, w, o);
  ctx.stroke();
};

const circle: Style = (ctx, f, w, h, o, st) => {
  const n = f.bands.length;
  const [cx, cy] = [w / 2, h / 2];
  const room = Math.min(w, h) / 2;
  const r = room * 0.42 * (1 + amp(f.bass, o) * 0.18);
  const reach = room - r - 4;
  ctx.lineCap = "round";
  ctx.lineWidth = Math.max(1.5, ((TAU * r) / (n * 2)) * 0.55);
  for (let i = 0; i < n * 2; i++) {
    // Mirrored so the lows meet at the top and the highs at the bottom.
    const band = i < n ? i : n * 2 - 1 - i;
    const a = (i / (n * 2)) * TAU - Math.PI / 2 + st.t * 0.002;
    const len = 2 + amp(f.bands[band], o) * reach;
    ctx.strokeStyle = colorAt(o.colors, band, n, o);
    ctx.beginPath();
    ctx.moveTo(cx + Math.cos(a) * (r + 3), cy + Math.sin(a) * (r + 3));
    ctx.lineTo(cx + Math.cos(a) * (r + 3 + len), cy + Math.sin(a) * (r + 3 + len));
    ctx.stroke();
  }
  ctx.beginPath();
  ctx.arc(cx, cy, r, 0, TAU);
  ctx.globalAlpha = 0.1 + f.level * 0.15;
  ctx.fillStyle = o.accent;
  ctx.fill();
  ctx.globalAlpha = 1;
};

const spectrum: Style = (ctx, f, w, h, o) => {
  const values = f.bands.map((v) => amp(v, o));
  ctx.beginPath();
  curve(ctx, values, 0, w, h, h * 0.94);
  ctx.lineTo(w, h);
  ctx.lineTo(0, h);
  ctx.closePath();
  ctx.globalAlpha = 0.28;
  ctx.fillStyle = across(ctx, w, o);
  ctx.fill();
  ctx.globalAlpha = 1;
  ctx.beginPath();
  curve(ctx, values, 0, w, h, h * 0.94);
  ctx.lineWidth = 2;
  ctx.lineJoin = "round";
  ctx.strokeStyle = across(ctx, w, o);
  ctx.stroke();
};

const vu: Style = (ctx, f, w, h, o, st) => {
  const [px, py] = [w / 2, h * 0.94];
  const r = Math.min(w * 0.46, h * 0.82);
  const at = (angle: number, d: number): [number, number] => [px + Math.sin(angle) * d, py - Math.cos(angle) * d];
  const TICKS = 10;
  ctx.lineCap = "round";
  for (let i = 0; i <= TICKS; i++) {
    const hot = i >= TICKS - 2; // the last 12 dB before full scale
    const angle = needle(i / TICKS);
    ctx.strokeStyle = hot ? (o.danger ?? o.accent) : o.dim;
    ctx.lineWidth = i % 5 === 0 ? 2 : 1;
    ctx.beginPath();
    ctx.moveTo(...at(angle, r));
    ctx.lineTo(...at(angle, r - (i % 5 === 0 ? 10 : 6)));
    ctx.stroke();
  }
  ctx.fillStyle = o.dim;
  ctx.font = `600 11px ${o.font ?? "sans-serif"}`;
  ctx.textAlign = "center";
  ctx.fillText("−60", ...at(needle(0), r + 12));
  ctx.fillText("0 dB", ...at(needle(1), r + 12));
  // Peak hold: falls back slowly so short peaks can be read.
  // Labelled in dB: level and peak are drawn as measured, the intensity setting does not apply here.
  st.peaks[0] = Math.max(f.peak, (st.peaks[0] ?? 0) - 0.006 * o.speed);
  ctx.fillStyle = o.accent;
  ctx.beginPath();
  ctx.arc(...at(needle(st.peaks[0]), r - 14), 2.5, 0, TAU);
  ctx.fill();
  ctx.strokeStyle = o.text;
  ctx.lineWidth = 2;
  ctx.beginPath();
  ctx.moveTo(px, py);
  ctx.lineTo(...at(needle(f.level), r - 4));
  ctx.stroke();
  ctx.fillStyle = o.text;
  ctx.beginPath();
  ctx.arc(px, py, 4, 0, TAU);
  ctx.fill();
};

const particles: Style = (ctx, f, w, h, o, st) => {
  const cap = DETAIL[o.detail].particles;
  // Born from the measured bass; where each one starts is the only random part.
  const born = Math.round(amp(f.bass, o) * 4) + (f.peak > 0.92 ? 2 : 0);
  for (let i = 0; i < born; i++) st.parts.push({ x: Math.random() * w, y: h, vx: (Math.random() - 0.5) * 0.8, vy: -(0.8 + Math.random() * 1.6 + f.bass * 2), life: 1 });
  if (st.parts.length > cap) st.parts.splice(0, st.parts.length - cap);
  const size = 1.5 + amp(f.treble, o) * 3;
  st.parts = st.parts.filter((p) => {
    p.x += p.vx * o.speed;
    p.y += p.vy * o.speed;
    p.life -= 0.012 * o.speed;
    return p.life > 0 && p.y > -size;
  });
  for (const p of st.parts) {
    ctx.globalAlpha = p.life;
    ctx.fillStyle = colorAt(o.colors, Math.round((p.x / w) * 31), 32, o);
    ctx.beginPath();
    ctx.arc(p.x, p.y, size * (0.5 + p.life / 2), 0, TAU);
    ctx.fill();
  }
  ctx.globalAlpha = 1;
};

const holo: Style = (ctx, f, w, h, o, st) => {
  // Three planes: the current spectrum in front, what it was a moment ago behind.
  st.hist.unshift(f.bands);
  st.hist.length = Math.min(st.hist.length, 9);
  ctx.fillStyle = o.dim;
  ctx.globalAlpha = 0.07;
  for (let y = 0; y < h; y += 4) ctx.fillRect(0, y, w, 1);
  ctx.lineJoin = "round";
  for (let k = 2; k >= 0; k--) {
    const values = (st.hist[k * 4] ?? st.hist[st.hist.length - 1]).map((v) => amp(v, o));
    const scale = 1 - k * 0.18;
    const width = w * scale;
    ctx.globalAlpha = 0.95 - k * 0.3;
    ctx.lineWidth = 2 - k * 0.5;
    ctx.strokeStyle = across(ctx, w, o);
    ctx.beginPath();
    curve(ctx, values, (w - width) / 2, width, h * (0.96 - k * 0.2), h * 0.5 * scale);
    ctx.stroke();
  }
  ctx.globalAlpha = 1;
};

const minimal: Style = (ctx, f, w, h, o) => {
  const len = Math.max(4, w * 0.8 * amp(f.level, o));
  ctx.lineCap = "round";
  ctx.lineWidth = 2;
  ctx.strokeStyle = o.accent;
  ctx.beginPath();
  ctx.moveTo(w / 2 - len / 2, h * 0.42);
  ctx.lineTo(w / 2 + len / 2, h * 0.42);
  ctx.stroke();
  [f.bass, f.mid, f.treble].forEach((v, i) => {
    ctx.globalAlpha = 0.35 + amp(v, o) * 0.65;
    ctx.fillStyle = colorAt(o.colors, i, 3, o);
    ctx.beginPath();
    ctx.arc(w / 2 + (i - 1) * 22, h * 0.68, 2 + amp(v, o) * 4, 0, TAU);
    ctx.fill();
  });
  ctx.globalAlpha = 1;
};

const STYLE: Record<VizStyle, Style> = { bars, wave, circle, spectrum, vu, particles, holo, minimal };

/** Draws one frame. The caller sizes and clears the canvas; nothing is drawn on a canvas too small to read. */
export function draw(ctx: Ctx, f: Frame, w: number, h: number, o: DrawOpts, st: DrawState) {
  if (w < 8 || h < 8 || !f.bands.length || !f.wave.length) return;
  st.t += o.speed;
  const [bw, bh] = [w * o.size, h * o.size];
  ctx.save();
  ctx.translate((w - bw) / 2, (h - bh) / 2);
  STYLE[o.style](ctx, f, bw, bh, o, st);
  ctx.restore();
}
