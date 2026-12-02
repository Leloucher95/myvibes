import { describe, expect, it } from "vitest";
import { contrast } from "./color";
import { coverFit, frostBlur, frostPath, frostSize, glassFloor, glassPanels, mix, readableOn, totalVeil } from "./glass";

// What is finally behind the text: the panel's tint at `alpha` over the veiled background.
const panel = (surface: string, alpha: number, shows: string, bg: string, veil: number) => mix(surface, mix(bg, shows, veil), alpha);

describe("glassFloor", () => {
  const dark = { surface: "#2a3058", text: "#d0d4ec", bg: "#1a1f3a" }; // the Glassmorphism theme
  const light = { surface: "#ffffff", text: "#555b66", bg: "#f2f3f5" };

  it("guarantees AA whatever shows through the glass", () => {
    for (const theme of [dark, light]) {
      for (const veil of [0.45, 0.56, 0.67]) {
        const a = glassFloor({ ...theme, veil });
        for (const shows of ["#ffffff", "#000000", "#ff0000", "#00ff66"]) {
          expect(contrast(theme.text, panel(theme.surface, a, shows, theme.bg, veil)), `${theme.bg} veil ${veil} over ${shows}`).toBeGreaterThanOrEqual(4.5);
        }
      }
    }
  });

  it("asks for no more tint than needed", () => {
    const veil = 0.45;
    const a = glassFloor({ ...dark, veil });
    expect(a).toBeGreaterThan(0);
    expect(contrast(dark.text, panel(dark.surface, a - 0.02, "#ffffff", dark.bg, veil))).toBeLessThan(4.5);
  });

  it("asks for less tint when more of the background is veiled", () => {
    expect(glassFloor({ ...dark, veil: 0.67 })).toBeLessThan(glassFloor({ ...dark, veil: 0.45 }));
    expect(glassFloor({ ...dark, veil: 1 })).toBe(0);
  });

  it("is fully opaque when the theme cannot do better, and for unreadable colours", () => {
    expect(glassFloor({ surface: "#777777", text: "#888888", bg: "#777777", veil: 0.5 })).toBe(1);
    expect(glassFloor({ surface: "nope", text: "#ffffff", bg: "#000000", veil: 0.5 })).toBe(1);
  });

  it("counts a translucent tint for what it really covers", () => {
    const veil = 0.45;
    const clear = { ...dark, surface: "#2a3058cc" }; // the same tint, 80 % opaque
    const a = glassFloor({ ...clear, veil });
    expect(a).toBeLessThan(1);
    expect(a).toBeGreaterThan(glassFloor({ ...dark, veil }));
    for (const shows of ["#ffffff", "#000000"]) {
      expect(contrast(dark.text, panel(dark.surface, a * 0.8, shows, dark.bg, veil)), shows).toBeGreaterThanOrEqual(4.5);
    }
    // Too clear to ever carry the text: as opaque as the theme allows.
    expect(glassFloor({ ...dark, surface: "#2a305820", veil })).toBe(1);
  });

  it("adds the veil of the blurred copy to the scrim that covers the whole background", () => {
    expect(totalVeil(0.45, 0)).toBeCloseTo(0.45);
    expect(totalVeil(0.45, 0.2)).toBeCloseTo(0.56);
    expect(totalVeil(0.45, 0.4)).toBeCloseTo(0.67);
  });
});

describe("coloured text on glass", () => {
  // Verre: its blue accent on a panel with a white picture behind.
  const verre = { surface: "#2c2c30", bg: "#0d0d12", veil: 0.67, opacity: 0.38 };
  const panels = glassPanels(verre);

  it("gives the two extremes a panel can look like", () => {
    expect(panels).toEqual([mix(verre.surface, mix(verre.bg, "#ffffff", verre.veil), verre.opacity), mix(verre.surface, mix(verre.bg, "#000000", verre.veil), verre.opacity)]);
  });

  it("keeps a colour that already reads well", () => {
    expect(readableOn("#ffffff", "#f5f5f7", panels)).toBe("#ffffff");
  });

  it("moves a colour towards the text colour, no further than AA needs", () => {
    const accent = "#0a84ff";
    expect(Math.min(...panels.map((p) => contrast(accent, p)))).toBeLessThan(4.5);
    const shown = readableOn(accent, "#f5f5f7", panels);
    for (const p of panels) expect(contrast(shown, p)).toBeGreaterThanOrEqual(4.5);
    expect(shown).not.toBe("#f5f5f7"); // still a blue
    expect(contrast(mix("#f5f5f7", accent, 0.05), panels[0])).toBeLessThan(4.5); // a smaller step was not enough
  });

  it("falls back to the text colour when nothing else can be read, or for an unreadable value", () => {
    expect(readableOn("#777777", "#7a7a7a", ["#777777"])).toBe("#7a7a7a");
    expect(readableOn("accent", "#ffffff", panels)).toBe("#ffffff");
  });
});

describe("mix", () => {
  it("blends like color-mix(in srgb)", () => {
    expect(mix("#000000", "#ffffff", 1)).toBe("#000000");
    expect(mix("#000000", "#ffffff", 0)).toBe("#ffffff");
    expect(mix("#102030", "#304050", 0.5)).toBe("#203040");
    expect(mix("#fff", "#000000", 0.5)).toBe("#808080");
  });
});

describe("frostPath", () => {
  it("draws one closed outline per panel", () => {
    expect(frostPath([{ x: 10, y: 20, w: 100, h: 50, r: [0, 0, 0, 0] }])).toBe("M10,20h100v50h-100v-50z");
    expect(frostPath([{ x: 10, y: 20, w: 100, h: 50, r: [8, 8, 0, 0] }])).toBe("M18,20h84a8,8 0 0 1 8,8v42h-100v-42a8,8 0 0 1 8,-8z");
  });

  it("skips panels that are not laid out and joins the others", () => {
    const a = { x: 0, y: 0, w: 10, h: 10, r: [0, 0, 0, 0] as [number, number, number, number] };
    expect(frostPath([])).toBe("");
    expect(frostPath([{ ...a, w: 0 }])).toBe("");
    expect(frostPath([a, { ...a, x: 20 }])).toBe("M0,0h10v10h-10v-10zM20,0h10v10h-10v-10z");
  });

  it("never lets a corner be larger than half the panel", () => {
    expect(frostPath([{ x: 0, y: 0, w: 40, h: 20, r: [999, 999, 999, 999] }])).toBe("M10,0h20a10,10 0 0 1 10,10v0a10,10 0 0 1 -10,10h-20a10,10 0 0 1 -10,-10v0a10,10 0 0 1 10,-10z");
  });
});

describe("the blurred copy", () => {
  it("is a small picture with the shape of the window", () => {
    expect(frostSize(1920, 1080)).toEqual([160, 90]);
    expect(frostSize(1000, 2000)).toEqual([160, 320]);
    expect(frostSize(0, 0)).toEqual([160, 1]);
  });

  it("blurs in proportion to its size, and to the depth of the glass", () => {
    expect(frostBlur(24, 1920, 1)).toBeCloseTo(2);
    expect(frostBlur(24, 1920, 1.5)).toBeCloseTo(3);
    expect(frostBlur(0, 1920, 1)).toBe(0);
    expect(frostBlur(24, 0, 1)).toBe(0);
  });

  it("covers its frame like the sharp picture does, with a margin for the blur", () => {
    expect(coverFit(1920, 1080, 160, 90, 0)).toEqual({ x: 0, y: 0, w: 160, h: 90 });
    expect(coverFit(1000, 1000, 160, 90, 0)).toEqual({ x: 0, y: -35, w: 160, h: 160 });
    const padded = coverFit(1920, 1080, 160, 90, 8)!;
    [padded.x, padded.y, padded.w, padded.h].forEach((v, i) => expect(v).toBeCloseTo([-8, -4.5, 176, 99][i]));
    expect(coverFit(0, 0, 160, 90, 0)).toBeNull();
  });
});
