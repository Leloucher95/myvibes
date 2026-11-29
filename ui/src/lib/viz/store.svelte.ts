import { getSetting, setSetting } from "../api";
import { DEFAULT_VIZ, parseViz, type VizSettings } from "./settings";

export const viz = $state({ settings: { ...DEFAULT_VIZ } });

export async function initViz() {
  viz.settings = parseViz(await getSetting("viz.settings"));
}

export function setViz(patch: Partial<VizSettings>) {
  // Through parseViz so nothing out of range is ever stored.
  viz.settings = parseViz(JSON.stringify({ ...viz.settings, ...patch }));
  return setSetting("viz.settings", JSON.stringify(viz.settings));
}
