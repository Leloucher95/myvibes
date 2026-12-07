import { describe, expect, it } from "vitest";
import { DEFAULT_VIZ, STYLES, effectiveViz, parseViz, shownStyle } from "./settings";

describe("parseViz", () => {
  it("falls back to the defaults", () => {
    expect(parseViz(null)).toEqual(DEFAULT_VIZ);
    expect(parseViz("{oops")).toEqual(DEFAULT_VIZ);
    expect(parseViz("[1,2]")).toEqual(DEFAULT_VIZ);
  });

  it("clamps numbers and refuses unknown values", () => {
    const v = parseViz('{"style":"lasers","intensity":9,"speed":-1,"size":0,"reactivity":"x","colorA":"red","colorB":"#00ff88","detail":"ultra","colors":"duo"}');
    expect(v).toEqual({ ...DEFAULT_VIZ, intensity: 2, speed: 0.25, size: 0.4, colorB: "#00ff88", colors: "duo", followTheme: false });
  });

  it("keeps a valid choice", () => {
    expect(parseViz(JSON.stringify({ ...DEFAULT_VIZ, style: "vu", detail: "high" })).style).toBe("vu");
    expect(STYLES).toHaveLength(8);
  });
});

describe("following the theme", () => {
  it("follows the theme until the user picks a style", () => {
    expect(parseViz(null).followTheme).toBe(true);
    // Settings saved before themes could suggest a style: the user's choice stays.
    expect(parseViz('{"style":"vu"}').followTheme).toBe(false);
    expect(parseViz('{"style":"vu","followTheme":true}').followTheme).toBe(true);
    expect(parseViz('{"followTheme":"yes"}').followTheme).toBe(true);
  });

  it("shows the theme's style only when asked, and when the theme names one", () => {
    const s = { ...DEFAULT_VIZ, style: "wave" as const };
    expect(shownStyle({ ...s, followTheme: true }, "vu")).toBe("vu");
    expect(shownStyle({ ...s, followTheme: true }, null)).toBe("wave");
    expect(shownStyle({ ...s, followTheme: false }, "vu")).toBe("wave");
  });
});

describe("effectiveViz", () => {
  const s = { ...DEFAULT_VIZ, style: "particles" as const, detail: "high" as const };

  it("pauses under reduced motion, unless the user asked to animate anyway", () => {
    expect(effectiveViz(s, { profile: "immersif", animate: true, reducedMotion: true }).paused).toBe(true);
    expect(effectiveViz({ ...s, force: true }, { profile: "immersif", animate: true, reducedMotion: true })).toEqual({ paused: false, style: "particles", detail: "high", every: 1 });
    expect(parseViz('{"force":"yes"}').force).toBe(false);
  });

  it("is simplified when animations are off", () => {
    expect(effectiveViz(s, { profile: "eco", animate: false, reducedMotion: false })).toEqual({ paused: false, style: "minimal", detail: "low", every: 3 });
  });

  it("keeps a style the user chose themself when animations are off, drawn lightly", () => {
    expect(effectiveViz({ ...s, followTheme: false }, { profile: "eco", animate: false, reducedMotion: false })).toEqual({ paused: false, style: "particles", detail: "low", every: 3 });
  });

  it("caps the detail on the balanced profile", () => {
    expect(effectiveViz(s, { profile: "equilibre", animate: true, reducedMotion: false })).toEqual({ paused: false, style: "particles", detail: "medium", every: 1 });
  });

  it("gives everything on the immersive profile", () => {
    expect(effectiveViz(s, { profile: "immersif", animate: true, reducedMotion: false })).toEqual({ paused: false, style: "particles", detail: "high", every: 1 });
  });
});
