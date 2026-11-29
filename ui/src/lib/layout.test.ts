import { describe, expect, it } from "vitest";
import { resolve, PRESETS, COLS, type Placement } from "./layout.svelte";

const overlaps = (items: Placement[]) =>
  items.filter((p) => p.visible).some((a, i, arr) => arr.some((b, j) => j !== i && a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h));

describe("layout resolve", () => {
  it("never leaves overlapping widgets", () => {
    const items = structuredClone(PRESETS[0].items);
    const moved = items.find((p) => p.id === "recent")!;
    moved.x = 2;
    moved.y = 0; // dropped on top of the player and stats
    const out = resolve(items, "recent");
    expect(overlaps(out)).toBe(false);
    expect(out.find((p) => p.id === "recent")!.y).toBe(0);
  });

  it("clamps size and position to the grid and widget minimums", () => {
    const items = structuredClone(PRESETS[0].items);
    const p = items.find((x) => x.id === "nowPlaying")!;
    Object.assign(p, { x: 20, w: 1, h: 40 });
    const out = resolve(items, "nowPlaying").find((x) => x.id === "nowPlaying")!;
    expect(out.w).toBe(3);
    expect(out.h).toBe(8);
    expect(out.x + out.w).toBeLessThanOrEqual(COLS);
  });

  it("presets are valid", () => {
    for (const l of PRESETS) expect(overlaps(l.items)).toBe(false);
  });
});
