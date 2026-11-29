import { describe, expect, it } from "vitest";
import { colorAt, ease, mixHex, needle, resample } from "./math";

describe("viz math", () => {
  it("resamples by keeping the loudest value of each bucket", () => {
    expect(resample([0.1, 0.9, 0.2, 0.4], 2)).toEqual([0.9, 0.4]);
    expect(resample([0.1, 0.2], 5)).toEqual([0.1, 0.2]);
    expect(resample([], 4)).toEqual([]);
  });

  it("eases towards the new frame according to the reactivity", () => {
    expect(ease([0], [1], 1)).toEqual([1]);
    expect(ease([0], [1], 0)[0]).toBeCloseTo(0.15);
    expect(ease([], [0.3], 0.5)).toEqual([0.3]);
  });

  it("swings the needle symmetrically", () => {
    expect(needle(0)).toBeLessThan(0);
    expect(needle(1)).toBeGreaterThan(0);
    expect(needle(0.5)).toBeCloseTo(0);
    expect(needle(7)).toBe(needle(1));
  });

  it("mixes colours", () => {
    expect(mixHex("#000000", "#ffffff", 0.5)).toBe("#808080");
    expect(mixHex("#ff0000", "#0000ff", 0)).toBe("#ff0000");
    const o = { accent: "#123456", a: "#000000", b: "#ffffff" };
    expect(colorAt("theme", 3, 10, o)).toBe("#123456");
    expect(colorAt("duo", 9, 10, o)).toBe("#ffffff");
    expect(colorAt("rainbow", 0, 10, o)).toMatch(/^hsl\(/);
  });
});
