import { describe, expect, it } from "vitest";
import { interleave, slotAt } from "./holo";

describe("holo gallery", () => {
  it("alternates two lists and keeps what is left of the longer one", () => {
    expect(interleave(["a", "b", "c"], [1, 2])).toEqual(["a", 1, "b", 2, "c"]);
    expect(interleave([], [1, 2])).toEqual([1, 2]);
  });

  it("places a slot along the path and says how many times it went round", () => {
    // 9 slots: slot 2 starts 2 steps in; after 2.5 steps it has passed the outer end once.
    expect(slotAt(2, 0, 9)).toEqual({ u: 2, turns: 0 });
    expect(slotAt(2, 2.5, 9)).toEqual({ u: 8.5, turns: 1 });
    // Scrolled back past the inner end: one turn the other way.
    expect(slotAt(8, -1.5, 9)).toEqual({ u: 0.5, turns: -1 });
    expect(slotAt(0, 18, 9)).toEqual({ u: 0, turns: 2 });
  });

  it("gives a slot a new card each turn, through the whole pool, whatever the direction", () => {
    const card = (k: number, turns: number, n: number) => slotAt.card(k, turns, 9, n);
    expect(card(2, 0, 30)).toBe(2);
    expect(card(2, 1, 30)).toBe(11);
    expect(card(2, 4, 30)).toBe(8); // 38 mod 30
    expect(card(2, -1, 30)).toBe(23); // -7 mod 30
    expect(card(5, 3, 4)).toBe(0); // a pool smaller than the gallery repeats
    expect(card(0, 0, 0)).toBe(-1); // nothing to show
  });
});
