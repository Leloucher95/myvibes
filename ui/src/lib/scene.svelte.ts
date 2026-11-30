import { invoke } from "@tauri-apps/api/core";
import { getSetting, on, setSetting } from "./api";
import type { ThemeEntry } from "./appearance.svelte";
import type { Credit, RemoteScene } from "./sceneLib";

/** A personal background (Rust `scenes::Scene`). */
export interface Scene { id: string; name: string; kind: "image" | "video"; path: string; fallbackPath: string | null; credit?: Credit | null; remoteId?: string | null }

/** The background layer is chosen on its own: changing it never changes the theme, and back. */
export type SceneChoice =
  | { kind: "theme" }
  | { kind: "generated"; preset: string; tint: string | null }
  | { kind: "themeBg"; themeId: string }
  | { kind: "file"; sceneId: string }
  /** The cover of the track being played, as soft colours; the theme's background when there is none. */
  | { kind: "cover" };

/** What the background layer draws. Paths are file system paths (turned into URLs by the view). */
export interface ResolvedBg { type: "generated" | "image" | "video"; preset: string | null; tint: string | null; path: string | null; fallbackPath: string | null }

/** Mirror of `themes::GENERATED` in Rust. */
export const PRESETS = ["none", "aurora", "particles", "waves", "grid", "stars"] as const;

export const scenesApi = {
  list: () => invoke<Scene[]>("scenes_list"),
  add: (path: string, name: string | null = null) => invoke<Scene>("scene_add", { path, name }),
  setFallback: (id: string, path: string) => invoke<Scene>("scene_set_fallback", { id, path }),
  remove: (id: string) => invoke<void>("scene_delete", { id }),
  catalog: () => invoke<RemoteScene[]>("scenes_catalog"),
  /** By id only: the download address never leaves the Rust side. */
  download: (id: string) => invoke<Scene>("scene_download", { id }),
  /** `lang`: "fr" for words typed by the user, "en" for the category shortcuts. */
  search: (query: string, page: number, lang: "fr" | "en") => invoke<{ scenes: RemoteScene[]; total: number; cached: boolean }>("scene_search", { query, page, lang }),
  keyStatus: () => invoke<[boolean, string]>("scene_key_status"),
};

const preset = (p: string) => ((PRESETS as readonly string[]).includes(p) ? p : "none");

function fromTheme(t: ThemeEntry | null): ResolvedBg {
  const b = t?.background;
  if (!t || !b || b.type === "generated") return { type: "generated", preset: preset(b?.src ?? "none"), tint: b?.tint ?? null, path: null, fallbackPath: null };
  return { type: b.type, preset: null, tint: null, path: t.backgroundPath, fallbackPath: t.fallbackPath };
}

/** Pure: a choice that points to something gone resolves like "follow the theme". */
export function resolveScene(choice: SceneChoice, activeTheme: ThemeEntry | null, themes: ThemeEntry[], scenes: Scene[]): ResolvedBg {
  switch (choice.kind) {
    case "generated":
      return { type: "generated", preset: preset(choice.preset), tint: choice.tint, path: null, fallbackPath: null };
    case "themeBg": {
      const t = themes.find((x) => x.id === choice.themeId);
      return fromTheme(t ?? activeTheme);
    }
    case "file": {
      const s = scenes.find((x) => x.id === choice.sceneId);
      return s ? { type: s.kind, preset: null, tint: null, path: s.path, fallbackPath: s.fallbackPath } : fromTheme(activeTheme);
    }
    default:
      return fromTheme(activeTheme);
  }
}

/**
 * What the layer actually draws. A video that cannot play (video off, profile, decode error)
 * shows its still image; without one, a generated scene: never a blank background.
 */
export function pickLayer(r: ResolvedBg, o: { videoOff: boolean; videoFailed: boolean }): { type: ResolvedBg["type"]; src: string; tint: string | null } {
  if (r.type === "video" && (o.videoOff || o.videoFailed) && !r.fallbackPath) return { type: "generated", src: "aurora", tint: null };
  return { type: r.type, src: r.preset ?? "none", tint: r.tint };
}

/** `play()` rejects with AbortError when a new load or a pause interrupts it: not a broken file. */
export const isRealPlayError = (e: unknown) => !(e instanceof DOMException && e.name === "AbortError");

const KINDS = ["theme", "generated", "themeBg", "file", "cover"];

/** The saved choice, or "follow the theme" when it is missing or unreadable. */
export function parseChoice(raw: string | null): SceneChoice {
  try {
    const c = JSON.parse(raw ?? "");
    if (c && KINDS.includes(c.kind)) return c;
  } catch {
    /* no or invalid saved choice */
  }
  return { kind: "theme" };
}

/** Path of the cover to paint the background with, or null (other choice, or no cover to show). */
export const coverBackdrop = (choice: SceneChoice, coverPath: string | null | undefined) => (choice.kind === "cover" && coverPath ? coverPath : null);

export const sceneState = $state({
  choice: { kind: "theme" } as SceneChoice,
  scenes: [] as Scene[],
  /** Remote id → 0..1 while it downloads. Kept here so the progress survives leaving the settings. */
  downloads: {} as Record<string, number>,
});

/** Downloads a catalogue scene or search hit and makes it the background. Throws the engine's message. */
export async function downloadScene(remoteId: string) {
  if (remoteId in sceneState.downloads) return;
  sceneState.downloads[remoteId] = 0;
  try {
    const s = await scenesApi.download(remoteId);
    await refreshScenes();
    await setScene({ kind: "file", sceneId: s.id });
  } finally {
    delete sceneState.downloads[remoteId];
  }
}

export async function setScene(c: SceneChoice) {
  sceneState.choice = c;
  await setSetting("scene.choice", JSON.stringify(c));
}

export async function refreshScenes() {
  try {
    sceneState.scenes = await scenesApi.list();
  } catch {
    sceneState.scenes = [];
  }
}

export async function initScene() {
  sceneState.choice = parseChoice(await getSetting("scene.choice"));
  on<{ id: string; done: number; total: number }>("scenes://progress", (p) => {
    if (p.id in sceneState.downloads) sceneState.downloads[p.id] = p.total > 0 ? p.done / p.total : 0;
  });
  await refreshScenes();
}
