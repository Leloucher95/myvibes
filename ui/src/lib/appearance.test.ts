import { describe, expect, it } from "vitest";
import { contrast, contrastIssues } from "./appearance.svelte";

describe("contrast", () => {
  it("matches WCAG reference values", () => {
    expect(contrast("#000000", "#ffffff")).toBeCloseTo(21, 0);
    expect(contrast("#777777", "#ffffff")).toBeCloseTo(4.48, 1);
  });

  it("flags unreadable pairs only", () => {
    const base = { "c-text": "#ffffff", "c-bg": "#000000", "c-surface": "#111111", "c-text-dim": "#aaaaaa", "c-accent": "#8b6cff", "c-accent-text": "#0f0d17" };
    expect(contrastIssues({}, base)).toEqual([]);
    expect(contrastIssues({ "c-text-dim": "#333333" }, base)).toHaveLength(1);
  });

  it("judges a translucent colour by what shows through it", () => {
    const base = { "c-text": "#111111", "c-bg": "#ffffff", "c-surface": "#f4f4f4", "c-text-dim": "#444444", "c-accent": "#3b2f99", "c-accent-text": "#ffffff" };
    // An almost clear black panel over a white background is light: dark text reads on it.
    expect(contrastIssues({ "c-surface": "#00000010" }, base)).toEqual([]);
    // An almost clear accent lets the light panel through: white text on it cannot be read.
    expect(contrastIssues({ "c-accent": "#3b2f9920" }, base)).toHaveLength(1);
    // A see-through background may end up over anything: the worst case counts.
    expect(contrastIssues({ "c-bg": "#ffffff40" }, base).length).toBeGreaterThan(0);
  });
});
