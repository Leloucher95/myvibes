import { describe, expect, it } from "vitest";
import { ENTRIES, TABS, fitCount, moveFocus, searchSettings, shownTabs } from "./settingsNav";

// Every .svelte source, to check that a search result points at a control that exists.
const sources = Object.values(import.meta.glob("./**/*.svelte", { query: "?raw", import: "default", eager: true }) as Record<string, string>).join("\n");

const raw = import.meta.glob("./**/*.svelte", { query: "?raw", import: "default", eager: true }) as Record<string, string>;
const file = (name: string) => raw[`./${name}.svelte`] ?? "";
// The component each settings screen renders.
const SCREEN_SOURCES: Record<string, string[]> = {
  appearance: [file("AppearanceSettings")],
  background: [file("BackgroundSettings")],
  scenes: [file("SceneLibrary")],
  typography: [file("TypographySettings")],
  audio: [file("AudioSettings"), file("NormalizeSettings")],
  visualizer: [file("VisualizerSettings")],
  library: [file("views/Settings"), file("EnrichSettings")],
  cleanup: [file("CleanupSettings")],
  downloads: [file("DownloadSettings")],
  help: [file("views/Settings")],
  about: [file("views/Settings")],
};

describe("settings tabs", () => {
  it("lists the eleven screens in order", () => {
    expect(TABS.map((t) => t.id)).toEqual(["appearance", "background", "scenes", "typography", "audio", "visualizer", "library", "cleanup", "downloads", "help", "about"]);
    expect(TABS.map((t) => t.label)).toEqual(["Apparence", "Fond", "Scènes", "Typographie", "Audio", "Visualiseur", "Bibliothèque", "Nettoyage", "Téléchargements", "Aide", "À propos"]);
  });

  it("shows as many tabs as fit, keeping room for the overflow button", () => {
    expect(fitCount(1200, 110, 40, 10)).toBe(10); // everything fits: no button needed
    expect(fitCount(1000, 110, 40, 10)).toBe(8); // (1000 - 40) / 110
    expect(fitCount(60, 110, 40, 10)).toBe(1); // never zero
    expect(fitCount(0, 0, 40, 10)).toBe(10); // not measured yet
  });

  it("keeps the open tab visible when it would be hidden", () => {
    const ids = (active: string, n: number) => shownTabs(active as never, n).map((t) => t.id);
    expect(ids("appearance", 3)).toEqual(["appearance", "background", "scenes"]);
    expect(ids("about", 3)).toEqual(["appearance", "background", "about"]);
    expect(ids("about", 10)).toHaveLength(10);
  });

  it("moves focus with the arrow keys, wrapping, and with Home and End", () => {
    expect(moveFocus(0, "ArrowRight", 4)).toBe(1);
    expect(moveFocus(3, "ArrowRight", 4)).toBe(0);
    expect(moveFocus(0, "ArrowLeft", 4)).toBe(3);
    expect(moveFocus(2, "Home", 4)).toBe(0);
    expect(moveFocus(1, "End", 4)).toBe(3);
    expect(moveFocus(1, "Enter", 4)).toBeNull();
  });

  it("leaves arrows with a modifier to the playback shortcuts (Ctrl+→ next track, Maj+→ seek)", () => {
    for (const mod of ["ctrlKey", "shiftKey", "altKey", "metaKey"]) expect(moveFocus(0, { key: "ArrowRight", [mod]: true }, 4), mod).toBeNull();
    expect(moveFocus(0, { key: "ArrowRight" }, 4)).toBe(1);
  });

  it("looks for a control in the screen that shows it", () => {
    for (const e of ENTRIES) if (e.target) expect(SCREEN_SOURCES[e.tab].some((f) => f.includes(`id="${e.target}"`)), `${e.label} → #${e.target}`).toBe(true);
  });
});

describe("settings search", () => {
  it("only knows screens that exist, and controls that exist", () => {
    const tabs = TABS.map((t) => t.id);
    for (const e of ENTRIES) {
      expect(tabs, e.label).toContain(e.tab);
      if (e.target) expect(sources, `${e.label} → #${e.target}`).toContain(`id="${e.target}"`);
    }
    for (const t of tabs) expect(ENTRIES.some((e) => e.tab === t), t).toBe(true);
  });

  it("finds a setting by what it does, without accents or case", () => {
    expect(searchSettings("egaliseur").map((e) => e.tab)).toContain("audio");
    expect(searchSettings("ÉGALISEUR").map((e) => e.tab)).toContain("audio");
    expect(searchSettings("doublons").map((e) => e.tab)).toEqual(["cleanup", "cleanup"]);
    expect(searchSettings("nettoyage")[0].tab).toBe("cleanup");
    expect(searchSettings("AUD").map((e) => e.target)).toContain("cleanup-titles");
    expect(searchSettings("corbeille").map((e) => e.target)).toContain("cleanup-dupes");
    expect(searchSettings("pixabay")[0].tab).toBe("scenes");
    expect(searchSettings("ondify").map((e) => e.target)).toEqual(["shell-layout"]);
  });

  it("needs every word to match", () => {
    expect(searchSettings("hauteur ligne").map((e) => e.target)).toEqual(["typo-line"]);
    expect(searchSettings("hauteur zzz")).toEqual([]);
    expect(searchSettings("   ")).toEqual([]);
  });
});
