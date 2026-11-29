import { describe, expect, it } from "vitest";
import type { Frame } from "./analysis";
import { draw, newState, type DrawOpts } from "./draw";
import { STYLES } from "./settings";

/** Records which drawing calls were made; every other canvas member is a no-op. */
function fakeCtx() {
  const calls: string[] = [];
  const ctx = new Proxy({} as Record<string, unknown>, {
    get: (t, k: string) => (k in t ? t[k] : (...args: unknown[]) => (calls.push(k), k === "createLinearGradient" || k === "createRadialGradient" ? { addColorStop() {} } : args.length)),
    set: (t, k: string, v) => ((t[k] = v), true),
  });
  return { ctx: ctx as unknown as CanvasRenderingContext2D, calls };
}

const opts = (style: DrawOpts["style"]): DrawOpts => ({ style, intensity: 1, speed: 1, size: 1, detail: "medium", colors: "theme", accent: "#8b6cff", dim: "#a8a1bb", text: "#f1eef8", a: "#8b6cff", b: "#3ddc97" });
const frame = (v: number): Frame => ({ bands: Array(32).fill(v), wave: Array(96).fill(v / 2), level: v, peak: v, bass: v, mid: v, treble: v });
const paints = (calls: string[]) => calls.filter((c) => ["fill", "fillRect", "stroke", "fillText"].includes(c)).length;

describe("draw", () => {
  for (const { id } of STYLES) {
    it(`${id}: draws a normal frame`, () => {
      const { ctx, calls } = fakeCtx();
      const st = newState();
      for (let i = 0; i < 5; i++) draw(ctx, frame(0.7), 320, 160, opts(id), st);
      expect(paints(calls)).toBeGreaterThan(0);
    });

    it(`${id}: survives silence and colour modes`, () => {
      const { ctx } = fakeCtx();
      expect(() => {
        draw(ctx, frame(0), 320, 160, opts(id), newState());
        draw(ctx, frame(1), 320, 160, { ...opts(id), colors: "duo", detail: "high", intensity: 2 }, newState());
        draw(ctx, frame(0.5), 320, 160, { ...opts(id), colors: "rainbow", detail: "low", size: 0.4 }, newState());
      }).not.toThrow();
    });

    it(`${id}: draws nothing on an empty canvas`, () => {
      const { ctx, calls } = fakeCtx();
      draw(ctx, frame(0.7), 0, 0, opts(id), newState());
      expect(calls).toEqual([]);
    });
  }

  it("vu: the needle reads the measured level whatever the intensity", () => {
    const run = (intensity: number) => {
      const moves: unknown[][] = [];
      const ctx = new Proxy({} as Record<string, unknown>, {
        get: (t, k: string) => (k in t ? t[k] : (...args: unknown[]) => (k === "lineTo" || k === "arc" ? moves.push([k, ...args]) : 0)),
        set: (t, k: string, v) => ((t[k] = v), true),
      }) as unknown as CanvasRenderingContext2D;
      draw(ctx, frame(0.5), 320, 160, { ...opts("vu"), intensity }, newState());
      return moves;
    };
    expect(run(2)).toEqual(run(1));
  });

  it("never keeps more particles than the detail level allows", () => {
    const { ctx } = fakeCtx();
    const st = newState();
    for (let i = 0; i < 400; i++) draw(ctx, frame(1), 320, 160, { ...opts("particles"), detail: "low" }, st);
    expect(st.parts.length).toBeLessThanOrEqual(40);
  });
});
