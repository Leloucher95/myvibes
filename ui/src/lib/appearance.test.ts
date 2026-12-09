import { describe, expect, it } from "vitest";
import { contrast, contrastIssues, parseGenCovers } from "./appearance.svelte";
import tokensCss from "./tokens/tokens.css?raw";

// The real bundled theme files, and the colours of the built-in default.
const bundled = Object.values(import.meta.glob("../../../themes/*/theme.json", { eager: true, import: "default" }) as Record<string, { id: string; tokens: Record<string, string> }>);
const defaults = Object.fromEntries([...tokensCss.matchAll(/--(c-[a-z0-9-]+):\s*(#[0-9a-f]{6})/g)].map((m) => [m[1], m[2]]));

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

describe("bundled themes", () => {
  it("keep every text at AA, the default palette included", () => {
    expect(bundled).toHaveLength(13);
    for (const t of [{ id: "par défaut", tokens: {} }, ...bundled]) {
      const v = (k: string) => t.tokens[k] ?? defaults[k];
      expect(contrastIssues(t.tokens, defaults), t.id).toEqual([]);
      // What the compositions also write: dim text on hovered panels and on the bare background.
      for (const ground of ["c-surface-2", "c-bg"]) expect(contrast(v("c-text-dim"), v(ground)), `${t.id}: secondaire sur ${ground}`).toBeGreaterThanOrEqual(4.5);
      expect(contrast(v("c-text"), v("c-surface-2")), `${t.id}: texte sur c-surface-2`).toBeGreaterThanOrEqual(4.5);
    }
  });
});

describe("generated covers setting", () => {
  it("is on until the user turns it off", () => {
    expect(parseGenCovers(null)).toBe(true);
    expect(parseGenCovers("0")).toBe(false);
    expect(parseGenCovers("1")).toBe(true);
  });
});
