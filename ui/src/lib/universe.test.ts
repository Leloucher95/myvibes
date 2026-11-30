import { describe, expect, it } from "vitest";
import { LAYOUT_NAMES, applyLook, immersiveLayout, resolveLook } from "./universe";
import { PRESETS } from "./layout.svelte";
import { CATEGORIES } from "./sceneLib";
import { clampLayout } from "./immersive.svelte";

describe("universe", () => {
  it("has a default for everything a theme leaves out", () => {
    expect(resolveLook(undefined)).toEqual({ material: "flat", player: "bar", mini: "clean", visualizer: null, layout: null, immersive: "three", scene: null });
  });

  it("keeps the whitelisted choices of a theme", () => {
    const l = resolveLook({ material: "holo", player: "floating", mini: "holo", visualizer: "vu", layout: "lecteur", immersive: "player-lyrics", scene: "cyberpunk" });
    expect(l).toEqual({ material: "holo", player: "floating", mini: "holo", visualizer: "vu", layout: "lecteur", immersive: "player-lyrics", scene: "cyberpunk" });
  });

  it("ignores what it does not know (theme made for another version)", () => {
    const l = resolveLook({ material: "lava", player: "bar; }", mini: "", visualizer: "lasers", layout: "x", immersive: "y", scene: "../z", script: "alert(1)" });
    expect(l).toEqual(resolveLook(undefined));
  });

  it("writes the look as attributes and removes them with the defaults", () => {
    const attrs = new Map<string, string>();
    const el = { setAttribute: (k: string, v: string) => attrs.set(k, v), removeAttribute: (k: string) => attrs.delete(k) };
    applyLook(resolveLook({ material: "holo", player: "deck", mini: "analog" }), el);
    expect(Object.fromEntries(attrs)).toEqual({ "data-material": "holo", "data-player": "deck", "data-mini": "analog" });
    applyLook(resolveLook(undefined), el);
    expect(attrs.size).toBe(0);
  });

  it("names home layouts that exist and scene categories that exist", () => {
    for (const name of Object.values(LAYOUT_NAMES)) expect(PRESETS.map((p) => p.name)).toContain(name);
    expect(Object.keys(LAYOUT_NAMES)).toEqual(["equilibre", "lecteur", "bibliotheque", "minimal"]);
    expect(resolveLook({ scene: CATEGORIES[3].id }).scene).toBe(CATEGORIES[3].id);
  });

  it("gives each immersive arrangement its zones", () => {
    const shown = (k: Parameters<typeof immersiveLayout>[0]) => [immersiveLayout(k).left.visible, immersiveLayout(k).right.visible];
    expect(shown("three")).toEqual([true, true]);
    expect(shown("player-lyrics")).toEqual([false, true]);
    expect(shown("player-only")).toEqual([false, false]);
    expect(shown("library-player")).toEqual([true, false]);
    // Whatever the arrangement, it fits a normal window as is.
    for (const k of ["three", "player-lyrics", "player-only", "library-player"] as const) expect(clampLayout(immersiveLayout(k), 1400)).toEqual(immersiveLayout(k));
  });
});
