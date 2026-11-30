import { describe, expect, it } from "vitest";
import { DEFAULT_TYPO, fontAvailable, fontStack, parseTypo, typoVars, validFontName } from "./typo";

describe("typography settings", () => {
  it("falls back to the defaults", () => {
    expect(parseTypo(null)).toEqual(DEFAULT_TYPO);
    expect(parseTypo("{oops")).toEqual(DEFAULT_TYPO);
    expect(parseTypo("[]")).toEqual(DEFAULT_TYPO);
  });

  it("clamps numbers", () => {
    const t = parseTypo('{"size":99,"weight":450,"spacing":5,"line":0}');
    // 18 px at most: beyond that, fixed-height rows (library, player bar) no longer hold two lines.
    expect([t.size, t.weight, t.spacing, t.line]).toEqual([18, 500, 0.1, 1.2]);
    expect(parseTypo('{"size":"big"}').size).toBeNull();
  });

  it("refuses font names that could escape a style", () => {
    const t = parseTypo(JSON.stringify({ ui: 'Arial"; } body { display:none', lyrics: "Georgia", extra: ["Bad;font", "Ink Free", 3] }));
    expect(t.ui).toBe("");
    expect(t.lyrics).toBe("Georgia");
    expect(t.extra).toEqual(["Ink Free"]);
    for (const bad of ["", "a".repeat(61), "url(x)", "A,B", "x{y}", "a'b"]) expect(validFontName(bad)).toBe(false);
    for (const ok of ["Segoe UI", "Cascadia Code", "Source Sans 3", "Noto-Sans"]) expect(validFontName(ok)).toBe(true);
  });

  it("detects a font by comparing widths with the fallbacks", () => {
    const widths = (installed: string[]) => (font: string) => (installed.some((n) => font.includes(`"${n}"`)) ? 111 : font.includes("monospace") ? 200 : 150);
    expect(fontAvailable("Georgia", widths(["Georgia"]))).toBe(true);
    expect(fontAvailable("Nope Sans", widths(["Georgia"]))).toBe(false);
    expect(fontAvailable("Bad;font", widths(["Bad;font"]))).toBe(false);
  });

  it("only writes what differs from the theme", () => {
    expect(typoVars(DEFAULT_TYPO)).toEqual({});
    const v = typoVars({ ...DEFAULT_TYPO, lyrics: "Georgia", size: 16, weight: 500 });
    expect(v["--font-lyrics"]).toBe(fontStack("Georgia"));
    expect(v["--font-lyrics"].startsWith('"Georgia", ')).toBe(true);
    expect(v["--font-size-base"]).toBe("16px");
    expect(v["--font-weight"]).toBe("500");
    expect(Object.keys(v)).toHaveLength(3);
  });
});
