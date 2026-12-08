import { getCurrentWindow } from "@tauri-apps/api/window";
import { getSetting, setSetting } from "./api";
import { currentLook } from "./appearance.svelte";
import { immersiveLayout } from "./universe";

/** Side zones of the immersive mode (the centre takes what is left). */
export type ZoneLayout = { left: { visible: boolean; width: number }; right: { visible: boolean; width: number } };

export const DEFAULT_LAYOUT: ZoneLayout = { left: { visible: true, width: 320 }, right: { visible: true, width: 380 } };
const MIN = 220;
const MAX = 560;
const CENTER = 360;

const copy = (l: ZoneLayout): ZoneLayout => ({ left: { ...l.left }, right: { ...l.right } });
const clampW = (w: number) => Math.round(Math.max(MIN, Math.min(MAX, w)));

/**
 * Pure: widths within 220–560 px and a centre of at least 360 px. Too narrow: the larger side
 * shrinks first, then the other; if that is still not enough the library (left) hides first.
 */
export function clampLayout(l: ZoneLayout, total: number): ZoneLayout {
  const out = copy(l);
  out.left.width = clampW(out.left.width);
  out.right.width = clampW(out.right.width);
  const sides = () => [out.left, out.right].filter((z) => z.visible);
  let excess = sides().reduce((s, z) => s + z.width, 0) - (total - CENTER);
  for (const z of [...sides()].sort((a, b) => b.width - a.width)) {
    if (excess <= 0) break;
    const cut = Math.min(excess, z.width - MIN);
    z.width -= cut;
    excess -= cut;
  }
  for (const z of [out.left, out.right]) {
    if (excess <= 0) break;
    if (z.visible) {
      z.visible = false;
      excess -= z.width;
    }
  }
  return out;
}

export function parseLayout(raw: string | null): ZoneLayout {
  try {
    const v = JSON.parse(raw ?? "");
    const side = (z: unknown, d: { visible: boolean; width: number }) =>
      z && typeof z === "object" && typeof (z as { width: unknown }).width === "number"
        ? { visible: (z as { visible: unknown }).visible !== false, width: clampW((z as { width: number }).width) }
        : { ...d };
    return { left: side(v?.left, DEFAULT_LAYOUT.left), right: side(v?.right, DEFAULT_LAYOUT.right) };
  } catch {
    return copy(DEFAULT_LAYOUT);
  }
}

const SPLITTERS = 24; // two 12 px splitters
const PADDING = 24; // the overlay's padding (2 × --space-3)

/** Width shared by the side zones and the centre: the zones row minus the splitters. */
export function availableWidth(windowWidth: number, zonesWidth: number | null): number {
  return (zonesWidth ?? windowWidth - PADDING) - SPLITTERS;
}

/** `layout` is what the user set; `shown` is that layout fitted to the current window. */
/** Under this window width the three zones do not fit side by side: one is shown at a time. */
export const COMPACT = 780;

/** `tools`: whether the top bar shows the zone buttons and « Disposition par défaut » (the user may hide them).
 *  `cover`: the Futuriste scene shows the cover of what plays where its visualizer stands. */
export const imm = $state({ open: false, layout: copy(DEFAULT_LAYOUT), shown: copy(DEFAULT_LAYOUT), wasFullscreen: false, fullscreen: false, compact: false, tools: true, cover: false });

function fit() {
  const zones = document.querySelector<HTMLElement>(".imm .zones");
  imm.shown = clampLayout(imm.layout, availableWidth(innerWidth, zones?.clientWidth ?? null));
  imm.compact = innerWidth < COMPACT;
}

const themeLayout = () => immersiveLayout(currentLook().immersive, currentLook().universe);

let busy = false; // a fullscreen switch is in flight: ignore repeated F11 until it settles
let returnFocus: HTMLElement | null = null;

let customized = false; // the user arranged the zones: the theme's arrangement no longer applies
const save = () => {
  customized = true;
  return setSetting("immersive.layout", JSON.stringify(imm.layout));
};

export async function initImmersive() {
  const raw = await getSetting("immersive.layout");
  customized = !!raw;
  imm.layout = parseLayout(raw);
  imm.tools = (await getSetting("immersive.tools")) !== "0";
  imm.cover = (await getSetting("immersive.cover")) === "1";
  fit();
  addEventListener("resize", fit);
}

/** The centre of the Futuriste scene: the cover of what plays, or the visualizer. */
export function setHoloCover(on: boolean) {
  imm.cover = on;
  return setSetting("immersive.cover", on ? "1" : "0");
}

/** Shows or hides the layout buttons of the top bar; the zones stay as they are. */
export function setLayoutTools(on: boolean) {
  imm.tools = on;
  return setSetting("immersive.tools", on ? "1" : "0");
}

/** Entering and leaving never touches playback (the audio engine does not depend on the UI). */
export async function openImmersive() {
  if (imm.open || busy) return;
  busy = true;
  returnFocus = document.activeElement instanceof HTMLElement ? document.activeElement : null;
  try {
    const w = getCurrentWindow();
    imm.wasFullscreen = await w.isFullscreen();
    await w.setFullscreen(true);
    imm.fullscreen = true;
  } catch {
    /* browser preview: no native window */
  }
  // Until the user arranges the zones, each theme opens on its own arrangement.
  if (!customized) imm.layout = themeLayout();
  imm.open = true;
  busy = false;
  requestAnimationFrame(fit);
}

export async function closeImmersive() {
  if (!imm.open || busy) return;
  busy = true;
  imm.open = false;
  try {
    await getCurrentWindow().setFullscreen(imm.wasFullscreen);
  } catch {
    /* browser preview */
  }
  imm.fullscreen = imm.wasFullscreen;
  busy = false;
  // Keyboard users land back where they were before entering.
  requestAnimationFrame(() => returnFocus?.focus());
}

export async function toggleFullscreen() {
  try {
    imm.fullscreen = !imm.fullscreen;
    await getCurrentWindow().setFullscreen(imm.fullscreen);
  } catch {
    /* browser preview */
  }
}

export function toggleZone(z: "left" | "right") {
  imm.layout[z].visible = !imm.shown[z].visible;
  fit();
  save();
}

export function setWidth(z: "left" | "right", px: number) {
  imm.layout[z].width = clampW(px);
  fit();
  save();
}

/** Back to the arrangement of the active theme, which is followed again from now on. */
export function resetLayout() {
  imm.layout = themeLayout();
  fit();
  customized = false;
  return setSetting("immersive.layout", "");
}
