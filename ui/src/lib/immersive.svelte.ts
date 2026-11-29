import { getCurrentWindow } from "@tauri-apps/api/window";
import { getSetting, setSetting } from "./api";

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

/** `layout` is what the user set; `shown` is that layout fitted to the current window. */
export const imm = $state({ open: false, layout: copy(DEFAULT_LAYOUT), shown: copy(DEFAULT_LAYOUT), wasFullscreen: false, fullscreen: false });

function fit() {
  imm.shown = clampLayout(imm.layout, innerWidth);
}

const save = () => setSetting("immersive.layout", JSON.stringify(imm.layout));

export async function initImmersive() {
  imm.layout = parseLayout(await getSetting("immersive.layout"));
  fit();
  addEventListener("resize", fit);
}

/** Entering and leaving never touches playback (the audio engine does not depend on the UI). */
export async function openImmersive() {
  if (imm.open) return;
  try {
    const w = getCurrentWindow();
    imm.wasFullscreen = await w.isFullscreen();
    await w.setFullscreen(true);
    imm.fullscreen = true;
  } catch {
    /* browser preview: no native window */
  }
  imm.open = true;
  fit();
}

export async function closeImmersive() {
  if (!imm.open) return;
  imm.open = false;
  try {
    await getCurrentWindow().setFullscreen(imm.wasFullscreen);
  } catch {
    /* browser preview */
  }
  imm.fullscreen = imm.wasFullscreen;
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

export function resetLayout() {
  imm.layout = copy(DEFAULT_LAYOUT);
  fit();
  save();
}
