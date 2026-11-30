import { invoke } from "@tauri-apps/api/core";
import { emit } from "@tauri-apps/api/event";
import { getSetting, setSetting, fileSrc } from "./api";
import { toast } from "./toast.svelte";
import { effectiveFx, DEFAULT_FX, type FxToggles } from "./fx";
import { applyLook, resolveLook } from "./universe";

export interface Background { type: "generated" | "image" | "video"; src: string; fallback?: string | null; tint?: string | null }
export interface Theme { id: string; name: string; version: number; tokens: Record<string, string>; background: Background; look?: Record<string, string> }
export interface ThemeEntry extends Theme { builtin: boolean; backgroundPath: string | null; fallbackPath: string | null }

export const themesApi = {
  list: () => invoke<ThemeEntry[]>("themes_list"),
  save: (theme: Theme, copyAssetsFrom: string | null = null) => invoke<ThemeEntry>("theme_save", { theme, copyAssetsFrom }),
  addAsset: (id: string, path: string) => invoke<string>("theme_add_asset", { id, path }),
  remove: (id: string) => invoke<void>("theme_delete", { id }),
  import: (folder: string) => invoke<ThemeEntry>("theme_import", { folder }),
  export: (id: string, dest: string) => invoke<string>("theme_export", { id, dest }),
};

/** Tokens a theme may set (mirror of `themes::TOKENS` in Rust). */
export const TOKEN_KEYS = [
  "c-bg", "c-surface", "c-surface-2", "c-border", "c-text", "c-text-dim", "c-accent", "c-accent-text",
  "c-danger", "c-success", "c-warning", "c-focus", "radius-s", "radius-m", "radius-l", "blur",
  "surface-opacity", "glass", "motion-speed", "font-ui", "font-display", "font-size-base", "shadow",
] as const;

export type Profile = "eco" | "equilibre" | "immersif";
export const PROFILES: { id: Profile; label: string; help: string }[] = [
  { id: "eco", label: "Économie", help: "Fond fixe, visualiseur simplifié, flou désactivé : consommation minimale" },
  { id: "equilibre", label: "Équilibré", help: "Animations à 30 images/s, flou léger" },
  { id: "immersif", label: "Immersif", help: "Tous les effets ; réduits automatiquement si le PC ralentit" },
];

/** Steps applied in order when frames get slow (cahier des charges §8). */
export const DEGRADE_STEPS = [
  "fréquence des animations réduite",
  "vidéo d'arrière-plan remplacée par son image",
  "effets de flou désactivés",
  "animation d'arrière-plan suspendue",
];

export const look = $state({
  themes: [] as ThemeEntry[],
  activeId: "",
  /** What the user chose ("auto" = detected at first launch). */
  profileChoice: "auto" as Profile | "auto",
  profile: "equilibre" as Profile,
  detected: "" as string,
  /** 0 = nothing reduced; n = first n DEGRADE_STEPS applied. */
  degrade: 0,
  previewing: false,
  /** Effects the user allows (capped by the profile, see effectiveFx). */
  fx: { ...DEFAULT_FX } as FxToggles,
  /** Frames per second the background actually drew in its last measured window (0 = still). */
  bgFps: 0,
});

/** Effects applied right now. */
export const fxNow = () => effectiveFx(look.profile, look.degrade, look.fx);

export const active = () => look.themes.find((t) => t.id === look.activeId) ?? null;

/** The active theme's universe (material, player, mini-player, visualizer, layouts). */
export const currentLook = () => resolveLook(active()?.look);

/** Writes the theme's tokens on :root. Only known keys are written; values were validated in Rust. */
export function applyTokens(tokens: Record<string, string>) {
  const root = document.documentElement.style;
  for (const k of TOKEN_KEYS) root.removeProperty(`--${k}`);
  for (const [k, v] of Object.entries(tokens)) if ((TOKEN_KEYS as readonly string[]).includes(k)) root.setProperty(`--${k}`, v);
}

function applyProfile() {
  const html = document.documentElement;
  html.classList.remove("perf-eco", "perf-equilibre", "perf-immersif");
  html.classList.add(`perf-${look.profile}`);
  html.classList.toggle("no-blur", !fxNow().blur);
}

export async function setTheme(id: string, persist = true) {
  look.activeId = id;
  const t = active();
  applyTokens(t?.tokens ?? {});
  applyLook(currentLook());
  if (persist) {
    await setSetting("theme.active", id);
    // The mini-player lives in another window: it reloads the theme when told.
    emit("appearance://changed").catch(() => {});
  }
}

export async function setProfile(choice: Profile | "auto") {
  look.profileChoice = choice;
  look.profile = choice === "auto" ? detectProfile() : choice;
  look.degrade = 0;
  applyProfile();
  await setSetting("perf.profile", choice);
}

export async function setFx(t: FxToggles) {
  look.fx = { ...t };
  applyProfile();
  await setSetting("fx.toggles", JSON.stringify(t));
}

function parseFx(raw: string | null): FxToggles {
  try {
    const v = JSON.parse(raw ?? "");
    return { video: v.video !== false, animations: v.animations !== false, blur: v.blur !== false };
  } catch {
    return { ...DEFAULT_FX };
  }
}

export function resetDegrade() {
  look.degrade = 0;
  applyProfile();
}

/** Called by the background loop when frames stay slow: one more step, never more than needed. */
export function degradeOnce() {
  if (look.profile === "eco" || look.degrade >= DEGRADE_STEPS.length) return;
  look.degrade++;
  applyProfile();
  if (look.degrade === DEGRADE_STEPS.length) toast("Effets visuels réduits pour garder la musique et l'interface fluides (Réglages → Apparence).", "info", 8000);
}

/** Hardware hint from what the WebView exposes (CPU threads, memory class, GPU name). */
export function detectProfile(): Profile {
  const cores = navigator.hardwareConcurrency || 2;
  const mem = (navigator as Navigator & { deviceMemory?: number }).deviceMemory ?? 4;
  let gpu = "";
  try {
    const gl = document.createElement("canvas").getContext("webgl");
    const ext = gl?.getExtension("WEBGL_debug_renderer_info");
    gpu = ext ? String(gl!.getParameter(ext.UNMASKED_RENDERER_WEBGL)) : "";
  } catch {
    /* no WebGL: treat as weak GPU */
  }
  const integrated = !gpu || /intel|uhd|hd graphics|iris|microsoft basic/i.test(gpu);
  look.detected = `${cores} threads · ${mem >= 8 ? "8 Go et +" : `${mem} Go`} · ${gpu || "GPU inconnu"}`;
  if (cores <= 2 || mem < 4) return "eco";
  if (cores <= 4 || integrated) return "equilibre";
  return "immersif";
}

/** Reads the themes and the saved choice (all the mini-player window needs of the appearance). */
export async function loadTheme() {
  try {
    look.themes = await themesApi.list();
  } catch (e) {
    toast(`Thèmes : ${e}`, "error");
  }
  const id = (await getSetting("theme.active")) ?? "live-wallpaper";
  await setTheme(look.themes.some((t) => t.id === id) ? id : "", false);
}

export async function initAppearance() {
  const choice = ((await getSetting("perf.profile")) ?? "auto") as Profile | "auto";
  look.profileChoice = choice;
  look.profile = choice === "auto" ? detectProfile() : choice;
  look.fx = parseFx(await getSetting("fx.toggles"));
  applyProfile();
  await loadTheme();
}

export const backgroundUrl = (t: ThemeEntry | null) => fileSrc(t?.backgroundPath);
export const fallbackUrl = (t: ThemeEntry | null) => fileSrc(t?.fallbackPath);

// ------------------------------------------------------------------ contrast (WCAG 2.x)

function luminance(hex: string): number {
  const h = hex.replace("#", "");
  const full = h.length <= 4 ? [...h.slice(0, 3)].map((c) => c + c).join("") : h.slice(0, 6);
  const [r, g, b] = [0, 2, 4].map((i) => parseInt(full.slice(i, i + 2), 16) / 255).map((c) => (c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4));
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

export function contrast(a: string, b: string): number {
  const [x, y] = [luminance(a), luminance(b)].sort((p, q) => q - p);
  return (x + 0.05) / (y + 0.05);
}

/** Pairs that must stay readable (AA = 4.5:1 for text). */
export function contrastIssues(tokens: Record<string, string>, base: Record<string, string>): string[] {
  const v = (k: string) => tokens[k] ?? base[k];
  const pairs: [string, string, string][] = [
    ["c-text", "c-bg", "texte sur le fond"],
    ["c-text", "c-surface", "texte sur les panneaux"],
    ["c-text-dim", "c-surface", "texte secondaire sur les panneaux"],
    ["c-accent-text", "c-accent", "texte sur l'accent"],
  ];
  return pairs
    .filter(([a, b]) => v(a) && v(b) && /^#[0-9a-f]{3,8}$/i.test(v(a)) && /^#[0-9a-f]{3,8}$/i.test(v(b)))
    .map(([a, b, label]) => [label, contrast(v(a), v(b))] as const)
    .filter(([, r]) => r < 4.5)
    .map(([label, r]) => `Contraste insuffisant (${r.toFixed(1)}:1, minimum 4,5:1) : ${label}`);
}
