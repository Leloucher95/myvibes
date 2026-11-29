import { on, player } from "../api";

/** One measure of the signal being played, sent by the Rust engine (`dsp::Analysis`). */
export interface Frame {
  /** Log-spaced bands, 30 Hz – 16 kHz, 0..1. */
  bands: number[];
  /** The last few milliseconds of signal, −1..1. */
  wave: number[];
  /** RMS and peak level on a −60..0 dB scale, 0..1. */
  level: number;
  peak: number;
  bass: number;
  mid: number;
  treble: number;
}

const num = (v: unknown, lo: number) => (typeof v === "number" && Number.isFinite(v) ? Math.max(lo, Math.min(1, v)) : 0);

/** A drawable frame, or null: the engine may restart or send nothing while paused. */
export function sanitizeFrame(v: unknown): Frame | null {
  if (!v || typeof v !== "object") return null;
  const f = v as Record<string, unknown>;
  if (!Array.isArray(f.bands) || !Array.isArray(f.wave) || !f.bands.length || !f.wave.length) return null;
  return {
    bands: f.bands.map((x) => num(x, 0)),
    wave: f.wave.map((x) => num(x, -1)),
    level: num(f.level, 0),
    peak: num(f.peak, 0),
    bass: num(f.bass, 0),
    mid: num(f.mid, 0),
    treble: num(f.treble, 0),
  };
}

type Listener = (f: Frame | null) => void;

/** Several visualizers, one request to the engine: it analyses only while someone listens. */
export function createHub(start: () => void, stop: () => void, later: (f: () => void) => void = (f) => f()) {
  const listeners = new Set<Listener>();
  let running = false;
  return {
    add(cb: Listener) {
      listeners.add(cb);
      if (!running) {
        running = true;
        start();
      }
      return () => {
        if (!listeners.delete(cb) || listeners.size) return;
        // Not at once: changing screen removes a visualizer and adds the next one in the same tick,
        // and an "off" then "on" pair of async commands could reach the engine out of order.
        later(() => {
          if (listeners.size || !running) return;
          running = false;
          stop();
        });
      };
    },
    push(v: unknown) {
      const f = sanitizeFrame(v);
      for (const cb of listeners) cb(f);
    },
  };
}

let unlisten: Promise<() => void> | undefined;
const hub = createHub(
  () => {
    unlisten = on<unknown>("player://analysis", (f) => hub.push(f));
    player({ type: "analysis", on: true });
  },
  () => {
    unlisten?.then((f) => f());
    player({ type: "analysis", on: false });
  },
  (f) => setTimeout(f, 300),
);

/** Frames while mounted; null means nothing is playing. Returns the function that stops listening. */
export const watchAnalysis = (cb: Listener) => hub.add(cb);
