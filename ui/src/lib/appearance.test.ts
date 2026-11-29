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
});
