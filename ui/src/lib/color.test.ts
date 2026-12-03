import { describe, expect, it } from "vitest";
import { alpha, contrastThrough, isHex, over, rgb, tintFrom } from "./color";

describe("translucent colours", () => {
  it("accepts the four ways a theme may write a colour", () => {
    for (const c of ["#fff", "#fff8", "#ffffff", "#ffffff80"]) expect(isHex(c), c).toBe(true);
    for (const c of ["#ff", "#fffff", "ffffff", "#gggggg"]) expect(isHex(c), c).toBe(false);
  });

  it("reads the alpha channel", () => {
    expect(alpha("#ffffff")).toBe(1);
    expect(alpha("#fff")).toBe(1);
    expect(alpha("#ffffff80")).toBeCloseTo(0.5, 2);
    expect(alpha("#fff0")).toBe(0);
  });

  it("shows a translucent colour over what is behind it", () => {
    expect(over("#ffffff80", "#000000")).toBe("#808080");
    expect(over("#ffffff", "#000000")).toBe("#ffffff");
    expect(over("#ffffff00", "#123456")).toBe("#123456");
  });
});

describe("contrastThrough", () => {
  it("is the plain contrast for opaque colours", () => {
    expect(contrastThrough("#000000", ["#ffffff"])).toBeCloseTo(21, 0);
  });

  it("looks through a translucent layer to the one under it", () => {
    // An almost clear dark panel over white is light: dark text reads on it, white text does not.
    expect(contrastThrough("#111111", ["#00000010", "#ffffff"])).toBeGreaterThan(12);
    expect(contrastThrough("#ffffff", ["#00000010", "#ffffff"])).toBeLessThan(1.5);
  });

  it("takes the worst of white and black behind a translucent last layer", () => {
    expect(contrastThrough("#ffffff", ["#00000080"])).toBeCloseTo(contrastThrough("#ffffff", ["#00000080", "#ffffff"]), 5);
    expect(contrastThrough("#ffffff", ["#00000080"])).toBeLessThan(4.5);
  });
});

describe("colour taken from a cover", () => {
  const picture = (...colours: string[]) => colours.flatMap((c) => [...rgb(c), 255]);

  it("keeps the hue of a vivid cover, at a lightness of its own", () => {
    const [r, g, b] = rgb(tintFrom(picture("#e4572e", "#f3a712", "#e4572e", "#101010"))!);
    expect(r).toBeGreaterThan(g);
    expect(g).toBeGreaterThan(b); // orange stays orange
    expect(Math.max(r, g, b) + Math.min(r, g, b)).toBe(306); // lightness 0.6, whatever the cover
  });

  it("gives nothing for a cover that is grey, black, white or of every colour", () => {
    expect(tintFrom(picture("#8a8d91", "#b9bcc0"))).toBeNull();
    expect(tintFrom(picture("#000000", "#050505"))).toBeNull();
    expect(tintFrom(picture("#ffffff", "#fafafa"))).toBeNull();
    expect(tintFrom(picture("#ff0000", "#00ff00", "#0000ff"))).toBeNull();
    expect(tintFrom([])).toBeNull();
  });
});
