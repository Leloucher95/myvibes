import type { ZoneLayout } from "./immersive.svelte";
import { CATEGORIES } from "./sceneLib";
import { STYLES, type VizStyle } from "./viz/settings";

// Mirror of `themes::LOOK` in Rust: what a theme may choose for its universe. Words only; a theme
// brings no CSS and no script, it picks among what Myvibes provides.
const MATERIALS = ["flat", "glass-light", "glass", "glass-deep", "holo", "neon", "paper", "analog", "oled"] as const;
const PLAYERS = ["bar", "floating", "pill", "deck"] as const;
const MINIS = ["clean", "glass", "holo", "modular", "analog", "dark"] as const;
const IMMERSIVES = ["three", "player-lyrics", "player-only", "library-player"] as const;
// The composition of the three zones and of the shell: `tokens/universes.css` reads `data-universe`.
const UNIVERSES = ["studio", "amoled", "anime", "cyberpunk", "orbital", "arena", "crystal", "cinema", "editorial", "organic", "analog", "liquid", "emerald", "sable"] as const;
export type Universe = (typeof UNIVERSES)[number];

/** The name of each composition, as shown next to a theme. */
export const UNIVERSE_LABEL: Record<Universe, string> = {
  studio: "Cinematic Studio", amoled: "Black Dimension", anime: "Japanese Dream", cyberpunk: "Neon Metropolis", orbital: "Orbital Interface",
  arena: "Immersive Arena", crystal: "Crystal Architecture", cinema: "Living Cinema", editorial: "Editorial Silence", organic: "Organic Flow",
  analog: "Analog Dreams", liquid: "Liquid Glass", emerald: "Emerald Luxury", sable: "Sable",
};

/** Home layout presets a theme can suggest (names of `layout.svelte.ts` PRESETS). */
export const LAYOUT_NAMES = { equilibre: "Équilibré", lecteur: "Lecteur", bibliotheque: "Bibliothèque", minimal: "Minimal" } as const;

/** Every value a theme may choose, key by key: the mirror of `themes::LOOK` (a test compares them). */
export const LOOK_VALUES = {
  material: MATERIALS,
  player: PLAYERS,
  mini: MINIS,
  visualizer: STYLES.map((s) => s.id),
  layout: Object.keys(LAYOUT_NAMES),
  immersive: IMMERSIVES,
  scene: CATEGORIES.map((c) => c.id as string),
  universe: UNIVERSES,
} as const;

export interface Look {
  material: (typeof MATERIALS)[number];
  player: (typeof PLAYERS)[number];
  mini: (typeof MINIS)[number];
  visualizer: VizStyle | null;
  layout: keyof typeof LAYOUT_NAMES | null;
  immersive: (typeof IMMERSIVES)[number];
  scene: string | null;
  universe: Universe;
}

const pick = <T extends string, D extends T | null>(v: string | undefined, list: readonly T[], fallback: D): T | D => (list.includes(v as T) ? (v as T) : fallback);

/** The look of a theme, with a default for whatever it leaves out or this version does not know. */
export function resolveLook(raw: Record<string, string> | undefined | null): Look {
  const r = raw ?? {};
  return {
    material: pick(r.material, MATERIALS, "flat"),
    player: pick(r.player, PLAYERS, "bar"),
    mini: pick(r.mini, MINIS, "clean"),
    visualizer: pick(r.visualizer, STYLES.map((s) => s.id), null),
    layout: pick(r.layout, Object.keys(LAYOUT_NAMES) as (keyof typeof LAYOUT_NAMES)[], null),
    immersive: pick(r.immersive, IMMERSIVES, "three"),
    scene: pick(r.scene, CATEGORIES.map((c) => c.id as string), null),
    universe: pick(r.universe, UNIVERSES, "studio"),
  };
}

/** Home layout a theme shows while the user has not picked one (the standard one if it names none). */
export const layoutName = (l: Look): string => (l.layout ? LAYOUT_NAMES[l.layout] : "Équilibré");

/** Writes the look on the root element; `tokens/materials.css` and the component variants read it. */
export function applyLook(l: Look, el: { setAttribute(k: string, v: string): void; removeAttribute(k: string): void } = document.documentElement) {
  for (const [name, value, fallback] of [["material", l.material, "flat"], ["player", l.player, "bar"], ["mini", l.mini, "clean"], ["universe", l.universe, "studio"]]) {
    if (value === fallback) el.removeAttribute(`data-${name}`);
    else el.setAttribute(`data-${name}`, value);
  }
}

/** The main window: the classic shell, floating panes (two side panes, a rail of shortcuts, the player as a
 *  capsule), or Ondify (one tinted side panel with the library under the navigation, a floating player). */
export type Shell = "classic" | "panes" | "ondify";
export type ShellChoice = Shell | "theme";
/** What the user chose; left to the theme, the compositions drawn with a shell of their own keep it. */
const THEME_SHELL: Partial<Record<Universe, Shell>> = { organic: "panes", sable: "ondify" };
export const effectiveShell = (choice: ShellChoice, universe: Universe): Shell => (choice === "theme" ? (THEME_SHELL[universe] ?? "classic") : choice);
/** The saved choice (setting `shell.layout`); anything this version does not know is left to the theme. */
export const parseShell = (raw: string | null): ShellChoice => (raw === "classic" || raw === "panes" || raw === "ondify" ? raw : "theme");

// Width of the side zones each composition opens with (playlist, lyrics); 320 and 380 otherwise.
const ZONE_WIDTHS: Partial<Record<Universe, [number, number]>> = {
  studio: [272, 340], amoled: [360, 360], cyberpunk: [340, 340], orbital: [340, 340], cinema: [260, 380], organic: [272, 380], emerald: [300, 300],
};

/** Zones of the immersive mode a theme starts with (the user can still show, hide and resize them). */
export function immersiveLayout(kind: Look["immersive"], universe: Universe = "studio"): ZoneLayout {
  const [left, right] = ZONE_WIDTHS[universe] ?? [320, 380];
  return {
    left: { visible: kind === "three" || kind === "library-player", width: left },
    right: { visible: kind === "three" || kind === "player-lyrics", width: right },
  };
}

/**
 * Light and deep glass fall back to standard glass while the GPU is an integrated one and the
 * background moves: that is when the blurred copy is redrawn all the time.
 */
export function effectiveMaterial(material: Look["material"], pc: { integratedGpu: boolean; animated: boolean }): Look["material"] {
  return pc.integratedGpu && pc.animated && (material === "glass-light" || material === "glass-deep") ? "glass" : material;
}

const MATERIAL_LABEL: Record<Look["material"], string> = { flat: "unis", "glass-light": "en verre léger", glass: "en verre", "glass-deep": "en verre profond", holo: "holographiques", neon: "à liseré lumineux", paper: "sobres, sans relief", analog: "façon appareil Hi-Fi", oled: "noir profond" };
const PLAYER_LABEL: Record<Look["player"], string> = { bar: "en barre", floating: "flottant", pill: "en pilule", deck: "façon platine" };

/** The choices of the theme editor, by their name. */
export const LOOK_NAMES = {
  material: { flat: "Unis", "glass-light": "Verre léger", glass: "Verre", "glass-deep": "Verre profond", holo: "Holographique", neon: "Liseré lumineux", paper: "Sobre, sans relief", analog: "Appareil Hi-Fi", oled: "Noir profond" } satisfies Record<Look["material"], string>,
  player: { bar: "Barre", floating: "Flottant", pill: "Pilule", deck: "Platine" } satisfies Record<Look["player"], string>,
  mini: { clean: "Épuré", glass: "Verre", holo: "Holographique", modular: "Modulaire", analog: "Analogique", dark: "Sombre" } satisfies Record<Look["mini"], string>,
};

/** One sentence saying what the theme's universe is made of. */
export function describeLook(l: Look): string {
  const viz = STYLES.find((s) => s.id === l.visualizer)?.label;
  return [`composition « ${UNIVERSE_LABEL[l.universe]} »`, `panneaux ${MATERIAL_LABEL[l.material]}`, `lecteur ${PLAYER_LABEL[l.player]}`, viz ? `visualiseur « ${viz} »` : ""].filter(Boolean).join(", ");
}
