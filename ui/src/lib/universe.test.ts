import { describe, expect, it } from "vitest";
import { LAYOUT_NAMES, LOOK_VALUES, UNIVERSE_LABEL, applyLook, effectiveMaterial, effectiveShell, immersiveLayout, layoutName, parseShell, resolveLook } from "./universe";
import themesRs from "../../../src-tauri/src/themes.rs?raw";
import universesCss from "./tokens/universes.css?raw";
import { PRESETS } from "./layout.svelte";
import { CATEGORIES } from "./sceneLib";
import { clampLayout } from "./immersive.svelte";
import { DEFAULT_THEME, openingTheme } from "./appearance.svelte";

// The real bundled theme files.
const bundled = Object.values(import.meta.glob("../../../themes/*/theme.json", { eager: true, import: "default" }) as Record<string, { id: string; look: Record<string, string> }>);

describe("universe", () => {
  it("understands every bundled theme's look as written (mirror of the Rust whitelist)", () => {
    expect(bundled).toHaveLength(13);
    for (const t of bundled) expect(resolveLook(t.look), t.id).toEqual(t.look);
  });

  it("opens a fresh install on Sable: full home, cover and lyrics, the wave", () => {
    const first = bundled.find((t) => t.id === DEFAULT_THEME)!;
    expect(first, DEFAULT_THEME).toBeTruthy();
    expect(resolveLook(first.look)).toMatchObject({ universe: "sable", layout: "equilibre", immersive: "player-lyrics", visualizer: "wave" });
  });

  it("never replaces a theme the user chose, and forgets one that is gone", () => {
    expect(openingTheme(null, bundled)).toBe(DEFAULT_THEME);
    expect(openingTheme("live-wallpaper", bundled)).toBe("live-wallpaper");
    expect(openingTheme("deleted-one", bundled)).toBe("");
  });

  it("offers exactly the choices the Rust validator accepts", () => {
    const block = themesRs.slice(themesRs.indexOf("pub const LOOK"), themesRs.indexOf("];", themesRs.indexOf("pub const LOOK")));
    const rust = Object.fromEntries([...block.matchAll(/\(\s*"([a-z]+)",\s*&\[([^\]]*)\]/g)].map((m) => [m[1], [...m[2].matchAll(/"([^"]+)"/g)].map((v) => v[1]).sort()]));
    expect(Object.keys(rust).sort()).toEqual(Object.keys(LOOK_VALUES).sort());
    for (const [key, values] of Object.entries(LOOK_VALUES)) expect([...values].sort(), key).toEqual(rust[key]);
  });

  it("knows the three depths of glass and the pill player", () => {
    expect(resolveLook({ material: "glass-light", player: "pill" })).toMatchObject({ material: "glass-light", player: "pill" });
    expect(resolveLook({ material: "glass-deep" }).material).toBe("glass-deep");
    expect(bundled.filter((t) => t.look.player === "pill").map((t) => t.id).sort()).toEqual(["glassmorphism", "nature", "verre", "vert"]);
  });

  it("lets the user choose the shell, and otherwise follows the theme", () => {
    expect(effectiveShell("theme", "organic")).toBe("panes");
    expect(effectiveShell("theme", "orbital")).toBe("classic");
    expect(effectiveShell("panes", "orbital")).toBe("panes");
    expect(effectiveShell("classic", "organic")).toBe("classic");
  });

  it("opens Sable in the Ondify shell, unless the user chose another", () => {
    expect(effectiveShell("theme", "sable")).toBe("ondify");
    expect(effectiveShell("classic", "sable")).toBe("classic");
    expect(effectiveShell("panes", "sable")).toBe("panes");
    expect(effectiveShell("ondify", "orbital")).toBe("ondify");
  });

  it("reads the saved shell, and leaves anything else to the theme", () => {
    for (const s of ["classic", "panes", "ondify", "theme"] as const) expect(parseShell(s)).toBe(s);
    for (const s of [null, "", "Ondify", "rail"]) expect(parseShell(s), String(s)).toBe("theme");
  });

  it("falls back to standard glass on an integrated GPU with a moving background", () => {
    const weak = { integratedGpu: true, animated: true };
    expect(effectiveMaterial("glass-deep", weak)).toBe("glass");
    expect(effectiveMaterial("glass-light", weak)).toBe("glass");
    expect(effectiveMaterial("glass-deep", { integratedGpu: true, animated: false })).toBe("glass-deep");
    expect(effectiveMaterial("glass-deep", { integratedGpu: false, animated: true })).toBe("glass-deep");
    expect(effectiveMaterial("holo", weak)).toBe("holo");
    expect(effectiveMaterial("glass", weak)).toBe("glass");
  });

  it("names the home layout of a theme, « Équilibré » when it suggests none", () => {
    expect(layoutName(resolveLook({ layout: "lecteur" }))).toBe("Lecteur");
    expect(layoutName(resolveLook(undefined))).toBe("Équilibré");
  });

  it("has a default for everything a theme leaves out", () => {
    expect(resolveLook(undefined)).toEqual({ material: "flat", player: "bar", mini: "clean", visualizer: null, layout: null, immersive: "three", scene: null, universe: "studio" });
  });

  it("keeps the whitelisted choices of a theme", () => {
    const l = resolveLook({ material: "holo", player: "floating", mini: "holo", visualizer: "vu", layout: "lecteur", immersive: "player-lyrics", scene: "cyberpunk", universe: "analog" });
    expect(l).toEqual({ material: "holo", player: "floating", mini: "holo", visualizer: "vu", layout: "lecteur", immersive: "player-lyrics", scene: "cyberpunk", universe: "analog" });
  });

  it("ignores what it does not know (theme made for another version)", () => {
    const l = resolveLook({ material: "lava", player: "bar; }", mini: "", visualizer: "lasers", layout: "x", immersive: "y", scene: "../z", universe: "url(x)", script: "alert(1)" });
    expect(l).toEqual(resolveLook(undefined));
  });

  it("writes the look as attributes and removes them with the defaults", () => {
    const attrs = new Map<string, string>();
    const el = { setAttribute: (k: string, v: string) => attrs.set(k, v), removeAttribute: (k: string) => attrs.delete(k) };
    applyLook(resolveLook({ material: "holo", player: "deck", mini: "analog", universe: "cinema" }), el);
    expect(Object.fromEntries(attrs)).toEqual({ "data-material": "holo", "data-player": "deck", "data-mini": "analog", "data-universe": "cinema" });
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

  it("gives each bundled theme a composition of its own, written in the stylesheet, and its three zones", () => {
    const universes = bundled.map((t) => t.look.universe);
    expect(new Set(universes).size).toBe(bundled.length);
    expect(universes).not.toContain("studio"); // the built-in default's
    for (const t of bundled) {
      expect(universesCss, t.id).toContain(`[data-universe="${t.look.universe}"] {`);
      // Sable, made for listening in the background, opens on the cover and the lyrics only.
      expect(t.look.immersive, t.id).toBe(t.id === "sable" ? "player-lyrics" : "three");
      // The widths a composition opens with fit a normal window as they are.
      const look = resolveLook(t.look);
      const layout = immersiveLayout(look.immersive, look.universe);
      expect(clampLayout(layout, 1400), t.id).toEqual(layout);
    }
    for (const u of LOOK_VALUES.universe) expect(UNIVERSE_LABEL[u], u).toBeTruthy();
    expect(UNIVERSE_LABEL.sable).toBe("Sable");
  });
});
