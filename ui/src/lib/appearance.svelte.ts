import { untrack } from "svelte";
import { invoke } from "@tauri-apps/api/core";
import { emit } from "@tauri-apps/api/event";
import { getSetting, setSetting, fileSrc } from "./api";
import { toast } from "./toast.svelte";
import { effectiveFx, DEFAULT_FX, type FxToggles } from "./fx";
import { applyLook, effectiveMaterial, effectiveShell, parseShell, resolveLook, type ShellChoice } from "./universe";
import { contrast, contrastThrough, isHex } from "./color";
import { isIntegratedGpu } from "./gpu";
import { glassFloor, glassPanels, readableOn, totalVeil } from "./glass";
import { remeasure } from "./frost.svelte";

export { contrast };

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
  { id: "eco", label: "Économie", help: "Vidéos, animations et flou coupés, transitions instantanées, visualiseur simplifié : la charge la plus faible" },
  { id: "equilibre", label: "Équilibré", help: "Animations plafonnées à 30 images/s, flou allégé, transitions raccourcies" },
  { id: "immersif", label: "Immersif", help: "Tous les effets, animations jusqu'à 60 images/s ; réduits d'eux-mêmes si l'affichage ralentit" },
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
  /** The universe being tried in the theme editor (null: the active theme's). */
  draft: null as Record<string, string> | null,
  /** Effects the user allows (capped by the profile, see effectiveFx). */
  fx: { ...DEFAULT_FX } as FxToggles,
  /** Frames per second the background actually drew in its last measured window (0 = still). */
  bgFps: 0,
  /** The background is a playing video or a running animation (set by Background.svelte). */
  bgAnimated: false,
  /** No GPU name, or an integrated one. */
  integratedGpu: false,
  /** Counts the times the tokens were written: what is drawn from them is drawn again. */
  tokens: 0,
  /** The shell of the main window the user wants ("theme": the active theme decides). */
  shell: "theme" as ShellChoice,
  /** Tracks without a cover show one drawn for them (`GenCover.svelte`); off: the note icon. */
  genCovers: true,
});

/** Generated covers are on until the user turns them off (setting `covers.generated`). */
export const parseGenCovers = (raw: string | null) => raw !== "0";

export async function setGenCovers(on: boolean) {
  look.genCovers = on;
  await setSetting("covers.generated", on ? "1" : "0");
  // The mini-player lives in another window: it reloads the appearance when told.
  emit("appearance://changed").catch(() => {});
}

/** Effects applied right now. */
export const fxNow = () => effectiveFx(look.profile, look.degrade, look.fx);

export const active = () => look.themes.find((t) => t.id === look.activeId) ?? null;

/** The active theme's universe (material, player, mini-player, visualizer, layouts). */
export const currentLook = () => resolveLook(look.draft ?? active()?.look);

/** What is applied: the theme's universe, with the depth of glass this computer can afford right now. */
export const shownLook = () => {
  const l = currentLook();
  // Floating panes take the shortcuts out of the player bar: it becomes the capsule drawn for them.
  // Ondify lays the player in a floating bar.
  const shell = shownShell();
  const player = shell === "panes" ? "pill" : shell === "ondify" ? "floating" : l.player;
  return { ...l, player, material: effectiveMaterial(l.material, { integratedGpu: look.integratedGpu, animated: look.bgAnimated }) };
};

/** The shell in place: the user's choice, or the theme's. */
export const shownShell = () => effectiveShell(look.shell, currentLook().universe);

function applyShown() {
  applyLook(shownLook());
  document.documentElement.setAttribute("data-shell", shownShell());
}

export async function setShell(choice: ShellChoice) {
  look.shell = choice;
  syncLook();
  await setSetting("shell.layout", choice);
}

/**
 * Keeps text readable on glass, for the colours and the material in place: writes the opacity
 * under which the tint of a panel must not go, and the coloured text colours as they can be read
 * on those panels.
 */
export function refreshGlass() {
  const root = document.documentElement;
  const style = getComputedStyle(root);
  const v = (name: string) => style.getPropertyValue(name).trim();
  const scrim = parseFloat(v("--scrim")) || 0;
  const blurred = fxNow().blur && parseFloat(v("--blur")) > 0;
  // Both tints are judged over the blurred copy and its veil.
  const veil = totalVeil(scrim, blurred ? parseFloat(v("--frost-veil")) || 0 : 0);
  const veils = [veil, veil];
  const surfaces = [v("--c-surface"), v("--c-surface-2")];
  const [text, dim, bg] = [v("--on-glass"), v("--on-glass-dim"), v("--c-bg")];
  const floors = surfaces.map((surface, i) => glassFloor({ surface, text: dim, bg, veil: veils[i] }));
  root.style.setProperty("--glass-floor", String(floors[0]));
  root.style.setProperty("--glass-floor-2", String(floors[1]));
  // The side bar lies on the scrim alone, outside the blurred copy: the item it marks as current
  // gets its own floor there, for the full text colour it is written in.
  root.style.setProperty("--glass-floor-bare", String(glassFloor({ surface: surfaces[1], text, bg, veil: scrim })));
  // A zone without a panel (tokens/universes.css): the background colour itself, as much as dim text needs.
  root.style.setProperty("--glass-floor-quiet", String(glassFloor({ surface: bg, text: dim, bg, veil: scrim })));
  const opacity = parseFloat(v("--surface-opacity"));
  const panels = surfaces.flatMap((surface, i) => glassPanels({ surface, bg, veil: veils[i], opacity: Math.max(Number.isFinite(opacity) ? opacity : 1, floors[i]) }));
  for (const name of ["accent", "danger", "warning", "success"]) root.style.setProperty(`--on-glass-${name}`, readableOn(v(`--c-${name}`), text, panels));
  remeasure(); // the corners of the panels may have changed with the tokens
}

/** Applies the universe that fits this computer right now, then what is derived from it. */
export function syncLook() {
  applyShown();
  refreshGlass();
  untrack(() => look.tokens++); // what is drawn from the tokens (the blurred copy) is drawn again
}

/** Writes the theme's tokens on :root. Only known keys are written; values were validated in Rust. */
export function applyTokens(tokens: Record<string, string>) {
  const root = document.documentElement.style;
  for (const k of TOKEN_KEYS) root.removeProperty(`--${k}`);
  for (const [k, v] of Object.entries(tokens)) if ((TOKEN_KEYS as readonly string[]).includes(k)) root.setProperty(`--${k}`, v);
  untrack(() => look.tokens++); // callers inside an effect (the editor's live preview) must not depend on it
  refreshGlass();
}

function applyProfile() {
  const html = document.documentElement;
  html.classList.remove("perf-eco", "perf-equilibre", "perf-immersif");
  html.classList.add(`perf-${look.profile}`);
  html.classList.toggle("no-blur", !fxNow().blur);
  refreshGlass();
}

export async function setTheme(id: string, persist = true) {
  look.activeId = id;
  const t = active();
  applyShown(); // before the tokens: the glass floor is computed for the material in place
  applyTokens(t?.tokens ?? {});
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
/** Name of the GPU as WebGL reports it ("" if it does not); also notes whether it is an integrated one. */
function detectGpu(): string {
  let gpu = "";
  try {
    const gl = document.createElement("canvas").getContext("webgl");
    const ext = gl?.getExtension("WEBGL_debug_renderer_info");
    gpu = ext ? String(gl!.getParameter(ext.UNMASKED_RENDERER_WEBGL)) : "";
  } catch {
    /* no WebGL: treat as weak GPU */
  }
  look.integratedGpu = isIntegratedGpu(gpu);
  return gpu;
}

export function detectProfile(): Profile {
  const cores = navigator.hardwareConcurrency || 2;
  const mem = (navigator as Navigator & { deviceMemory?: number }).deviceMemory ?? 4;
  const gpu = detectGpu();
  look.detected = `${cores} threads · ${mem >= 8 ? "8 Go et +" : `${mem} Go`} · ${gpu || "GPU inconnu"}`;
  if (cores <= 2 || mem < 4) return "eco";
  if (cores <= 4 || look.integratedGpu) return "equilibre";
  return "immersif";
}

/** The theme of an install where none was ever chosen; a theme the user chose is never replaced. */
export const DEFAULT_THEME = "sable";

/** The theme to open with: the saved choice, else the default; "" (built-in tokens) if it is gone. */
export function openingTheme(saved: string | null, themes: { id: string }[]): string {
  const id = saved ?? DEFAULT_THEME;
  return themes.some((t) => t.id === id) ? id : "";
}

/** Reads the themes and the saved choice (all the mini-player window needs of the appearance). */
export async function loadTheme() {
  try {
    look.themes = await themesApi.list();
  } catch (e) {
    toast(`Thèmes : ${e}`, "error");
  }
  look.genCovers = parseGenCovers(await getSetting("covers.generated"));
  await setTheme(openingTheme(await getSetting("theme.active"), look.themes), false);
}

export async function initAppearance() {
  const choice = ((await getSetting("perf.profile")) ?? "auto") as Profile | "auto";
  look.profileChoice = choice;
  look.profile = choice === "auto" ? detectProfile() : choice;
  if (choice !== "auto") detectGpu(); // the depth of glass depends on it whatever the profile
  look.fx = parseFx(await getSetting("fx.toggles"));
  look.shell = parseShell(await getSetting("shell.layout"));
  applyProfile();
  await loadTheme();
}

export const backgroundUrl = (t: ThemeEntry | null) => fileSrc(t?.backgroundPath);
export const fallbackUrl = (t: ThemeEntry | null) => fileSrc(t?.fallbackPath);

// ------------------------------------------------------------------ contrast (WCAG 2.x)

/**
 * Pairs that must stay readable (AA = 4.5:1 for text): a text colour, then what lies under it, from
 * the nearest layer down. A translucent layer is judged with what shows through it.
 */
export function contrastIssues(tokens: Record<string, string>, base: Record<string, string>): string[] {
  const v = (k: string) => tokens[k] ?? base[k] ?? "";
  const pairs: [string, string[], string][] = [
    ["c-text", ["c-bg"], "texte sur le fond"],
    ["c-text", ["c-surface", "c-bg"], "texte sur les panneaux"],
    ["c-text-dim", ["c-surface", "c-bg"], "texte secondaire sur les panneaux"],
    ["c-accent-text", ["c-accent", "c-surface", "c-bg"], "texte sur l'accent"],
  ];
  return pairs
    .filter(([text, layers]) => [text, ...layers].every((k) => isHex(v(k))))
    .map(([text, layers, label]) => [label, contrastThrough(v(text), layers.map(v))] as const)
    .filter(([, r]) => r < 4.5)
    .map(([label, r]) => `Contraste insuffisant (${r.toFixed(1)}:1, minimum 4,5:1) : ${label}`);
}
