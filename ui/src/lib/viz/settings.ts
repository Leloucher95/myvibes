import type { Profile } from "../appearance.svelte";

export const STYLES = [
  { id: "bars", label: "Barres de fréquences" },
  { id: "wave", label: "Onde audio" },
  { id: "circle", label: "Cercle réactif" },
  { id: "spectrum", label: "Spectre" },
  { id: "vu", label: "Vumètre analogique" },
  { id: "particles", label: "Particules" },
  { id: "holo", label: "Holographique" },
  { id: "minimal", label: "Minimaliste" },
] as const;
export type VizStyle = (typeof STYLES)[number]["id"];

export type Detail = "low" | "medium" | "high";
export const DETAILS: { id: Detail; label: string }[] = [
  { id: "low", label: "Léger" },
  { id: "medium", label: "Normal" },
  { id: "high", label: "Fin" },
];
/** What a detail level means for the renderers. */
export const DETAIL: Record<Detail, { bands: number; wave: number; particles: number }> = {
  low: { bands: 16, wave: 48, particles: 40 },
  medium: { bands: 32, wave: 96, particles: 90 },
  high: { bands: 48, wave: 128, particles: 160 },
};

export type ColorMode = "theme" | "duo" | "rainbow";
export const COLOR_MODES: { id: ColorMode; label: string }[] = [
  { id: "theme", label: "Couleur du thème" },
  { id: "duo", label: "Deux couleurs" },
  { id: "rainbow", label: "Arc-en-ciel" },
];

export interface VizSettings {
  style: VizStyle;
  /** Amplitude of the drawing, 0.5–2. */
  intensity: number;
  /** Speed of what moves on its own (falling peaks, particles, rotation), 0.25–2. */
  speed: number;
  /** Share of the available area that is used, 0.4–1. */
  size: number;
  /** 0 = very smooth, 1 = every frame as measured. */
  reactivity: number;
  detail: Detail;
  colors: ColorMode;
  colorA: string;
  colorB: string;
  /** Animate even though Windows asks for reduced motion (the user's explicit choice). */
  force: boolean;
  /** Use the style the active theme suggests; switched off as soon as the user picks a style. */
  followTheme: boolean;
}

// The two colours are the user's own setting (mode « Deux couleurs »), not a component style.
export const DEFAULT_VIZ: VizSettings = { style: "bars", intensity: 1, speed: 1, size: 1, reactivity: 0.6, detail: "medium", colors: "theme", colorA: "#8b6cff", colorB: "#3ddc97", force: false, followTheme: true };

const clamp = (v: unknown, lo: number, hi: number, d: number) => (typeof v === "number" && Number.isFinite(v) ? Math.max(lo, Math.min(hi, v)) : d);
const oneOf = <T extends string>(v: unknown, list: readonly { id: T }[], d: T) => (list.some((x) => x.id === v) ? (v as T) : d);
const hex = (v: unknown, d: string) => (typeof v === "string" && /^#[0-9a-f]{6}$/i.test(v) ? v : d);

/** Whatever was stored, the result is a valid setting. */
export function parseViz(raw: string | null): VizSettings {
  let v: Record<string, unknown> = {};
  try {
    const p = JSON.parse(raw ?? "");
    if (p && typeof p === "object" && !Array.isArray(p)) v = p;
  } catch {
    /* defaults */
  }
  const d = DEFAULT_VIZ;
  return {
    style: oneOf(v.style, STYLES, d.style),
    intensity: clamp(v.intensity, 0.5, 2, d.intensity),
    speed: clamp(v.speed, 0.25, 2, d.speed),
    size: clamp(v.size, 0.4, 1, d.size),
    reactivity: clamp(v.reactivity, 0, 1, d.reactivity),
    detail: oneOf(v.detail, DETAILS, d.detail),
    colors: oneOf(v.colors, COLOR_MODES, d.colors),
    colorA: hex(v.colorA, d.colorA),
    colorB: hex(v.colorB, d.colorB),
    force: v.force === true,
    // Settings saved before themes could suggest a style carry the user's own choice: it stays.
    followTheme: typeof v.followTheme === "boolean" ? v.followTheme : !("style" in v),
  };
}

/** The style to draw: the theme's suggestion while the user follows it, else the user's own. */
export const shownStyle = (s: VizSettings, themeStyle: VizStyle | null): VizStyle => (s.followTheme && themeStyle ? themeStyle : s.style);

/**
 * What is really drawn: reduced motion pauses (unless the user chose to animate anyway); with animations off (Économie profile, automatic
 * reduction, user toggle) the theme's style gives way to the light one, three times less often; the balanced
 * profile caps the level of detail.
 */
export function effectiveViz(s: VizSettings, env: { profile: Profile; animate: boolean; reducedMotion: boolean }): { paused: boolean; style: VizStyle; detail: Detail; every: number } {
  if (env.reducedMotion && !s.force) return { paused: true, style: "minimal", detail: "low", every: 3 };
  // A style the user picked themself stays theirs: drawn at low detail and three times less often.
  if (!env.animate) return { paused: false, style: s.followTheme ? "minimal" : s.style, detail: "low", every: 3 };
  const detail = env.profile === "immersif" || s.detail === "low" ? s.detail : "medium";
  return { paused: false, style: s.style, detail, every: 1 };
}
