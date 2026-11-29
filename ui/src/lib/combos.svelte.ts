import { getSetting, setSetting } from "./api";
import { look, setTheme, setFx } from "./appearance.svelte";
import { sceneState, setScene, type SceneChoice } from "./scene.svelte";
import type { FxToggles } from "./fx";

/** A saved "interface + background" pair (prompt §3), optionally with the effect toggles. */
export type Combo = { name: string; themeId: string; scene: SceneChoice; fx?: FxToggles };

const MAX = 50;

/** Pure: tolerant reading of the saved list; a name appears once (the last one wins). */
export function parseCombos(raw: string | null): Combo[] {
  let list: unknown;
  try {
    list = JSON.parse(raw ?? "");
  } catch {
    return [];
  }
  if (!Array.isArray(list)) return [];
  const byName = new Map<string, Combo>();
  for (const c of list) {
    if (!c || typeof c.name !== "string" || !c.name.trim() || typeof c.themeId !== "string" || !c.themeId) continue;
    const scene: SceneChoice = c.scene && typeof c.scene.kind === "string" ? c.scene : { kind: "theme" };
    byName.delete(c.name);
    byName.set(c.name, { name: c.name, themeId: c.themeId, scene, ...(c.fx ? { fx: c.fx } : {}) });
  }
  return [...byName.values()].slice(-MAX);
}

export const comboState = $state({ list: [] as Combo[] });

const persist = () => setSetting("combos", JSON.stringify(comboState.list));

export async function initCombos() {
  comboState.list = parseCombos(await getSetting("combos"));
}

/** Saves what is shown now under `name` (same name replaces). */
export async function saveCombo(name: string) {
  const n = name.trim();
  if (!n) return;
  const c: Combo = { name: n, themeId: look.activeId || "default", scene: $state.snapshot(sceneState.choice) as SceneChoice, fx: { ...look.fx } };
  comboState.list = parseCombos(JSON.stringify([...comboState.list, c]));
  await persist();
}

export async function applyCombo(c: Combo) {
  // A theme deleted since: the default interface, the background still applies.
  await setTheme(look.themes.some((t) => t.id === c.themeId) ? c.themeId : "");
  await setScene(c.scene);
  if (c.fx) await setFx(c.fx);
}

export async function deleteCombo(name: string) {
  comboState.list = comboState.list.filter((c) => c.name !== name);
  await persist();
}
