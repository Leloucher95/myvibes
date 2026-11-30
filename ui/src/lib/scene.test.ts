import { describe, expect, it } from "vitest";
import { resolveScene, pickLayer, isRealPlayError, coverBackdrop, parseChoice, type Scene, type ResolvedBg } from "./scene.svelte";
import type { ThemeEntry } from "./appearance.svelte";

const theme = (id: string, background: ThemeEntry["background"], backgroundPath: string | null = null): ThemeEntry => ({
  id, name: id, version: 1, tokens: {}, background, builtin: true, backgroundPath, fallbackPath: null,
});
const a = theme("a", { type: "generated", src: "aurora", tint: "#112233" });
const b = theme("b", { type: "video", src: "loop.mp4", fallback: null }, "C:\\themes\\b\\loop.mp4");
const themes = [a, b];
const scene: Scene = { id: "rain-abc123", name: "Pluie", kind: "video", path: "C:\\scenes\\rain\\media.mp4", fallbackPath: "C:\\scenes\\rain\\fallback.jpg" };

describe("resolveScene", () => {
  it("follows the active theme by default", () => {
    expect(resolveScene({ kind: "theme" }, a, themes, [])).toEqual({ type: "generated", preset: "aurora", tint: "#112233", path: null, fallbackPath: null });
  });

  it("keeps another theme's background whatever theme is active", () => {
    const withA = resolveScene({ kind: "themeBg", themeId: "b" }, a, themes, []);
    expect(withA.type).toBe("video");
    expect(withA.path).toBe("C:\\themes\\b\\loop.mp4");
    expect(resolveScene({ kind: "themeBg", themeId: "b" }, b, themes, [])).toEqual(withA);
  });

  it("uses a personal scene with its fallback image", () => {
    expect(resolveScene({ kind: "file", sceneId: scene.id }, a, themes, [scene])).toEqual({
      type: "video", preset: null, tint: null, path: scene.path, fallbackPath: scene.fallbackPath,
    });
  });

  it("falls back to the theme when the chosen scene or theme no longer exists", () => {
    const own = resolveScene({ kind: "theme" }, a, themes, []);
    expect(resolveScene({ kind: "file", sceneId: "missing" }, a, themes, [scene])).toEqual(own);
    expect(resolveScene({ kind: "themeBg", themeId: "deleted" }, a, themes, [])).toEqual(own);
  });

  it("draws a generated preset with its tint, unknown presets as none", () => {
    expect(resolveScene({ kind: "generated", preset: "stars", tint: "#ff0000" }, a, themes, [])).toMatchObject({ type: "generated", preset: "stars", tint: "#ff0000" });
    expect(resolveScene({ kind: "generated", preset: "lava", tint: null }, a, themes, []).preset).toBe("none");
  });

  it("shows nothing generated when no theme is active", () => {
    expect(resolveScene({ kind: "theme" }, null, themes, []).preset).toBe("none");
  });
});

describe("pickLayer", () => {
  const video: ResolvedBg = { type: "video", preset: null, tint: null, path: "C:/scenes/v.mp4", fallbackPath: null };
  it("never leaves a video scene blank when video is off or failed and there is no still image", () => {
    expect(pickLayer(video, { videoOff: true, videoFailed: false })).toEqual({ type: "generated", src: "aurora", tint: null });
    expect(pickLayer(video, { videoOff: false, videoFailed: true })).toEqual({ type: "generated", src: "aurora", tint: null });
  });
  it("keeps the video layer when it can play or has a still image", () => {
    expect(pickLayer(video, { videoOff: false, videoFailed: false }).type).toBe("video");
    expect(pickLayer({ ...video, fallbackPath: "C:/scenes/f.jpg" }, { videoOff: true, videoFailed: false }).type).toBe("video");
  });
  it("passes generated scenes through", () => {
    expect(pickLayer({ type: "generated", preset: "stars", tint: "#fff", path: null, fallbackPath: null }, { videoOff: true, videoFailed: false })).toEqual({ type: "generated", src: "stars", tint: "#fff" });
  });
});

describe("isRealPlayError", () => {
  it("ignores a play() interrupted by a new load or a pause", () => {
    expect(isRealPlayError(new DOMException("interrupted", "AbortError"))).toBe(false);
    expect(isRealPlayError(new DOMException("unsupported", "NotSupportedError"))).toBe(true);
  });
});

describe("cover backdrop", () => {
  it("uses the cover only when that background is chosen and a cover exists", () => {
    expect(coverBackdrop({ kind: "cover" }, "C:\covers\a.jpg")).toBe("C:\covers\a.jpg");
    expect(coverBackdrop({ kind: "cover" }, null)).toBeNull();
    expect(coverBackdrop({ kind: "theme" }, "C:\covers\a.jpg")).toBeNull();
  });

  it("keeps the theme's background underneath (track without a cover, nothing playing)", () => {
    expect(resolveScene({ kind: "cover" }, a, themes, [])).toEqual(resolveScene({ kind: "theme" }, a, themes, []));
  });

  it("reads a saved choice, whatever was stored", () => {
    expect(parseChoice('{"kind":"cover"}')).toEqual({ kind: "cover" });
    expect(parseChoice('{"kind":"lasers"}')).toEqual({ kind: "theme" });
    expect(parseChoice("{oops")).toEqual({ kind: "theme" });
    expect(parseChoice(null)).toEqual({ kind: "theme" });
  });
});
