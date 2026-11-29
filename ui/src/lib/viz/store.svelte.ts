import { getSetting, setSetting } from "../api";
import { DEFAULT_VIZ, parseViz, type VizSettings } from "./settings";

export const viz = $state({ settings: { ...DEFAULT_VIZ } });

export async function initViz() {
  viz.settings = parseViz(await getSetting("viz.settings"));
}

/** `store: false` while a slider is being dragged: the screen follows, the database waits for the release. */
export async function setViz(patch: Partial<VizSettings>, store = true) {
  // Through parseViz so nothing out of range is ever kept.
  viz.settings = parseViz(JSON.stringify({ ...viz.settings, ...patch }));
  if (store) await setSetting("viz.settings", JSON.stringify(viz.settings));
}
