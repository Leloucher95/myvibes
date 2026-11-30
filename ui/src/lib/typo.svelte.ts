import { emit } from "@tauri-apps/api/event";
import { getSetting, setSetting } from "./api";
import { CANDIDATES, DEFAULT_TYPO, TYPO_VARS, fontAvailable, parseTypo, typoVars, type TypoSettings } from "./typo";

export const typo = $state({ settings: { ...DEFAULT_TYPO }, installed: [] as string[] });

// On <body>: the theme writes its tokens on <html>, so a theme change never erases these.
function apply() {
  const style = document.body.style;
  for (const v of TYPO_VARS) style.removeProperty(v);
  for (const [k, v] of Object.entries(typoVars(typo.settings))) style.setProperty(k, v);
}

function measurer() {
  const ctx = document.createElement("canvas").getContext("2d");
  return (font: string) => {
    if (!ctx) return 0;
    ctx.font = `72px ${font}`;
    return ctx.measureText("mmmmmmmmmmlli Wj@0").width;
  };
}

export async function initTypo() {
  typo.settings = parseTypo(await getSetting("typo.settings"));
  apply();
}

/** Looks for the candidate fonts on this computer (once, when the settings are opened). */
export function detectFonts() {
  if (typo.installed.length) return;
  const width = measurer();
  typo.installed = [...new Set([...CANDIDATES, ...typo.settings.extra])].filter((n) => fontAvailable(n, width)).sort((a, b) => a.localeCompare(b, "fr"));
}

/** `store: false` while a slider is being dragged. */
export async function setTypo(patch: Partial<TypoSettings>, store = true) {
  typo.settings = parseTypo(JSON.stringify({ ...typo.settings, ...patch }));
  apply();
  if (store) {
    await setSetting("typo.settings", JSON.stringify(typo.settings));
    emit("appearance://changed").catch(() => {});
  }
}

/** Adds a font typed by the user to the lists, only if it is installed here. */
export function addFont(name: string): boolean {
  const n = name.trim();
  if (!fontAvailable(n, measurer())) return false;
  if (!typo.installed.includes(n)) typo.installed = [...typo.installed, n].sort((a, b) => a.localeCompare(b, "fr"));
  if (!typo.settings.extra.includes(n)) setTypo({ extra: [...typo.settings.extra, n] });
  return true;
}
