/** Typography chosen by the user, on top of the theme. "" / null = keep what the theme gives. */
export interface TypoSettings {
  ui: string;
  display: string;
  lyrics: string;
  /** px, 12–18 (beyond that, fixed-height rows no longer hold two lines). */
  size: number | null;
  /** 300–700 by hundreds (body text; headings keep their own weight). */
  weight: number;
  /** em, −0.02–0.1. */
  spacing: number;
  /** Unitless line height, 1.2–1.8. */
  line: number;
  /** Fonts the user added by name (checked as installed when added). */
  extra: string[];
}

export const DEFAULT_TYPO: TypoSettings = { ui: "", display: "", lyrics: "", size: null, weight: 400, spacing: 0, line: 1.4, extra: [] };

export const WEIGHTS: Record<number, string> = { 300: "Léger", 400: "Normal", 500: "Moyen", 600: "Demi-gras", 700: "Gras" };

/** Fonts commonly found on Windows. Each one is offered only after `fontAvailable` found it. */
export const CANDIDATES = [
  "Segoe UI Variable Text", "Segoe UI Variable Display", "Segoe UI", "Bahnschrift", "Calibri", "Candara", "Corbel", "Verdana", "Tahoma",
  "Trebuchet MS", "Arial", "Century Gothic", "Franklin Gothic Medium", "Cambria", "Constantia", "Georgia", "Garamond", "Palatino Linotype",
  "Sitka Text", "Times New Roman", "Cascadia Code", "Consolas", "Courier New", "Lucida Console", "Comic Sans MS", "Ink Free", "Segoe Print",
  "Segoe Script", "Gabriola", "Impact",
];

/** A name that can be written into a font-family value: no quote, comma, brace or other CSS syntax. */
export const validFontName = (name: unknown): name is string => typeof name === "string" && /^[\p{L}\p{N}][\p{L}\p{N} -]{0,59}$/u.test(name);

/**
 * Installed or not: text set in a missing font falls back to the generic family, so its width equals
 * the fallback's. Two fallbacks, in case the font happens to be as wide as one of them.
 */
export function fontAvailable(name: string, width: (font: string) => number): boolean {
  if (!validFontName(name)) return false;
  return ["monospace", "serif"].some((generic) => width(`"${name}", ${generic}`) !== width(generic));
}

/** The font, then readable replacements if it is missing on this computer. */
export const fontStack = (name: string) => `"${name}", "Segoe UI Variable Text", "Segoe UI", system-ui, sans-serif`;

const clamp = (v: unknown, lo: number, hi: number, d: number) => (typeof v === "number" && Number.isFinite(v) ? Math.max(lo, Math.min(hi, v)) : d);
const font = (v: unknown) => (validFontName(v) ? v : "");

/** Whatever was stored, the result is a valid setting. */
export function parseTypo(raw: string | null): TypoSettings {
  let v: Record<string, unknown> = {};
  try {
    const p = JSON.parse(raw ?? "");
    if (p && typeof p === "object" && !Array.isArray(p)) v = p;
  } catch {
    /* defaults */
  }
  const d = DEFAULT_TYPO;
  return {
    ui: font(v.ui),
    display: font(v.display),
    lyrics: font(v.lyrics),
    size: typeof v.size === "number" && Number.isFinite(v.size) ? Math.round(clamp(v.size, 12, 18, 14)) : null,
    weight: Math.round(clamp(v.weight, 300, 700, d.weight) / 100) * 100,
    spacing: Math.round(clamp(v.spacing, -0.02, 0.1, d.spacing) * 100) / 100,
    line: Math.round(clamp(v.line, 1.2, 1.8, d.line) * 100) / 100,
    extra: Array.isArray(v.extra) ? v.extra.filter(validFontName).slice(0, 20) : [],
  };
}

/** CSS variables to set; a value left to the theme is simply absent. */
export function typoVars(t: TypoSettings): Record<string, string> {
  const out: Record<string, string> = {};
  if (t.ui) out["--font-ui"] = fontStack(t.ui);
  if (t.display) out["--font-display"] = fontStack(t.display);
  if (t.lyrics) out["--font-lyrics"] = fontStack(t.lyrics);
  if (t.size !== null) out["--font-size-base"] = `${t.size}px`;
  if (t.weight !== DEFAULT_TYPO.weight) out["--font-weight"] = String(t.weight);
  if (t.spacing !== DEFAULT_TYPO.spacing) out["--letter-spacing"] = `${t.spacing}em`;
  if (t.line !== DEFAULT_TYPO.line) out["--line-height"] = String(t.line);
  return out;
}

export const TYPO_VARS = ["--font-ui", "--font-display", "--font-lyrics", "--font-size-base", "--font-weight", "--letter-spacing", "--line-height"];
