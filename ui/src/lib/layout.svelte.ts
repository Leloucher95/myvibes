import { getSetting, setSetting } from "./api";

export type WidgetId = "nowPlaying" | "recent" | "added" | "playlists" | "favorites" | "stats" | "visualizer" | "shortcuts" | "mixes";
export const WIDGETS: Record<WidgetId, { label: string; minW: number; minH: number }> = {
  nowPlaying: { label: "Lecteur", minW: 3, minH: 2 },
  recent: { label: "Écoutés récemment", minW: 4, minH: 2 },
  added: { label: "Ajoutés récemment", minW: 4, minH: 2 },
  playlists: { label: "Playlists", minW: 3, minH: 2 },
  favorites: { label: "Favoris", minW: 3, minH: 2 },
  stats: { label: "Statistiques", minW: 3, minH: 2 },
  visualizer: { label: "Visualiseur", minW: 3, minH: 2 },
  shortcuts: { label: "Raccourcis", minW: 2, minH: 1 },
  mixes: { label: "Mix du jour", minW: 4, minH: 2 },
};
export const COLS = 12;

export interface Placement { id: WidgetId; x: number; y: number; w: number; h: number; visible: boolean }
export interface Layout { name: string; builtin?: boolean; items: Placement[] }

const P = (id: WidgetId, x: number, y: number, w: number, h: number, visible = true): Placement => ({ id, x, y, w, h, visible });
const all = (items: Placement[]) => {
  const ids = Object.keys(WIDGETS) as WidgetId[];
  return [...items, ...ids.filter((i) => !items.some((p) => p.id === i)).map((i, n) => P(i, 0, 100 + n * 2, WIDGETS[i].minW, WIDGETS[i].minH, false))];
};

export const PRESETS: Layout[] = [
  { name: "Équilibré", builtin: true, items: all([P("nowPlaying", 0, 0, 4, 3), P("stats", 4, 0, 4, 2), P("shortcuts", 8, 0, 4, 2), P("visualizer", 4, 2, 8, 2), P("mixes", 0, 4, 12, 3), P("recent", 0, 7, 12, 3), P("added", 0, 10, 12, 3)]) },
  { name: "Lecteur", builtin: true, items: all([P("nowPlaying", 0, 0, 6, 4), P("visualizer", 6, 0, 6, 4), P("recent", 0, 4, 12, 3)]) },
  { name: "Bibliothèque", builtin: true, items: all([P("added", 0, 0, 12, 3), P("recent", 0, 3, 12, 3), P("playlists", 0, 6, 6, 3), P("favorites", 6, 6, 6, 3)]) },
  { name: "Minimal", builtin: true, items: all([P("nowPlaying", 0, 0, 6, 3), P("shortcuts", 6, 0, 6, 2)]) },
];

const overlap = (a: Placement, b: Placement) => a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h;

/** Keeps `moved` where the user put it and pushes overlapping widgets down, then packs everything up. */
export function resolve(items: Placement[], movedId: WidgetId): Placement[] {
  const out = items.map((p) => ({ ...p }));
  const moved = out.find((p) => p.id === movedId)!;
  moved.w = Math.max(WIDGETS[moved.id].minW, Math.min(COLS, moved.w));
  moved.h = Math.max(WIDGETS[moved.id].minH, Math.min(8, moved.h));
  moved.x = Math.max(0, Math.min(COLS - moved.w, moved.x));
  moved.y = Math.max(0, moved.y);
  const others = out.filter((p) => p !== moved && p.visible).sort((a, b) => a.y - b.y || a.x - b.x);
  const placed: Placement[] = moved.visible ? [moved] : [];
  for (const p of others) {
    // Compact: lift each widget as high as it can go without overlapping what is already placed.
    let y = 0;
    while (placed.some((q) => overlap({ ...p, y }, q))) y++;
    p.y = y;
    placed.push(p);
  }
  return out;
}

export const layoutState = $state({
  /** The saved choice was read. */
  loaded: false,
  /** The user picked a layout: a theme's suggestion no longer applies. */
  chosen: false,
  custom: [] as Layout[],
  activeName: "Équilibré",
  editing: false,
  current: structuredClone(PRESETS[0].items) as Placement[],
  undo: [] as Placement[][],
  redo: [] as Placement[][],
});

export const allLayouts = () => [...PRESETS, ...layoutState.custom];

export async function initLayout() {
  try {
    layoutState.custom = JSON.parse((await getSetting("layout.custom")) ?? "[]");
  } catch {
    layoutState.custom = [];
  }
  const saved = await getSetting("layout.active");
  layoutState.chosen = !!saved;
  selectLayout(saved || "Équilibré", false);
  layoutState.loaded = true;
}

export function selectLayout(name: string, persist = true) {
  const l = allLayouts().find((x) => x.name === name) ?? PRESETS[0];
  if (persist) layoutState.chosen = true;
  layoutState.activeName = l.name;
  layoutState.current = all(structuredClone(l.items));
  layoutState.undo = [];
  layoutState.redo = [];
  if (persist) setSetting("layout.active", l.name);
}

export function change(next: Placement[]) {
  layoutState.undo.push(structuredClone($state.snapshot(layoutState.current)) as Placement[]);
  if (layoutState.undo.length > 50) layoutState.undo.shift();
  layoutState.redo = [];
  layoutState.current = next;
}

export function undo() {
  const prev = layoutState.undo.pop();
  if (!prev) return;
  layoutState.redo.push(structuredClone($state.snapshot(layoutState.current)) as Placement[]);
  layoutState.current = prev;
}

export function redo() {
  const next = layoutState.redo.pop();
  if (!next) return;
  layoutState.undo.push(structuredClone($state.snapshot(layoutState.current)) as Placement[]);
  layoutState.current = next;
}

/** Saves the current arrangement: overwrites a custom layout, or creates one from a preset. */
export async function saveLayout(name: string) {
  const items = structuredClone($state.snapshot(layoutState.current)) as Placement[];
  const i = layoutState.custom.findIndex((l) => l.name === name);
  if (i >= 0) layoutState.custom[i] = { name, items };
  else layoutState.custom.push({ name, items });
  await setSetting("layout.custom", JSON.stringify(layoutState.custom));
  layoutState.activeName = name;
  layoutState.chosen = true;
  await setSetting("layout.active", name);
}

/** Shows the layout the active theme suggests (never saved), unless the user picked one. */
export function suggestLayout(name: string) {
  if (!layoutState.loaded || layoutState.chosen || layoutState.editing || layoutState.activeName === name) return;
  selectLayout(name, false);
}

/** Forgets the user's pick: the layout the active theme suggests applies again (see App.svelte). */
export function followThemeLayout() {
  layoutState.chosen = false;
  return setSetting("layout.active", "");
}

export async function deleteLayout(name: string) {
  layoutState.custom = layoutState.custom.filter((l) => l.name !== name);
  await setSetting("layout.custom", JSON.stringify(layoutState.custom));
  selectLayout("Équilibré");
}
