import { beforeEach, describe, expect, it, vi } from "vitest";
import { immersiveLayout } from "./universe";

// A theme only suggests the home layout and the immersive zones: what the user chose always wins.
const h = vi.hoisted(() => ({ saved: new Map<string, string>(), theme: {} as Record<string, string> }));
vi.mock("./api", () => ({
  getSetting: async (k: string) => h.saved.get(k) ?? null,
  setSetting: async (k: string, v: string) => void h.saved.set(k, v),
}));
vi.mock("./appearance.svelte", async () => {
  const { resolveLook } = await import("./universe");
  return { currentLook: () => resolveLook(h.theme) };
});
vi.mock("@tauri-apps/api/window", () => ({
  getCurrentWindow: () => {
    throw new Error("no native window");
  },
}));

beforeEach(() => {
  h.saved.clear();
  h.theme = {};
  vi.resetModules();
});

describe("home layout", () => {
  it("shows what the theme suggests until the user picks a layout", async () => {
    const l = await import("./layout.svelte");
    l.suggestLayout("Lecteur"); // the saved choice is not read yet: nothing moves
    expect(l.layoutState.activeName).toBe("Équilibré");
    await l.initLayout();
    l.suggestLayout("Lecteur");
    expect(l.layoutState.activeName).toBe("Lecteur");
    expect(h.saved.has("layout.active")).toBe(false); // a suggestion is never saved
    l.selectLayout("Bibliothèque");
    l.suggestLayout("Minimal");
    expect(l.layoutState.activeName).toBe("Bibliothèque");
  });

  it("keeps a layout saved earlier, whatever the theme", async () => {
    h.saved.set("layout.active", "Minimal");
    const l = await import("./layout.svelte");
    await l.initLayout();
    l.suggestLayout("Lecteur");
    expect(l.layoutState.activeName).toBe("Minimal");
  });

  it("follows the theme again when asked, and still after a restart", async () => {
    h.saved.set("layout.active", "Minimal");
    const l = await import("./layout.svelte");
    await l.initLayout();
    await l.followThemeLayout();
    l.suggestLayout("Lecteur");
    expect(l.layoutState.activeName).toBe("Lecteur");
    vi.resetModules();
    const again = await import("./layout.svelte");
    await again.initLayout();
    again.suggestLayout("Bibliothèque");
    expect(again.layoutState.activeName).toBe("Bibliothèque");
  });
});

describe("immersive zones", () => {
  beforeEach(() => {
    vi.stubGlobal("document", { querySelector: () => null, activeElement: null });
    vi.stubGlobal("HTMLElement", class {});
    vi.stubGlobal("innerWidth", 1400);
    vi.stubGlobal("addEventListener", () => {});
    vi.stubGlobal("requestAnimationFrame", (f: () => void) => f());
  });
  const zones = (m: { imm: { layout: { left: { visible: boolean }; right: { visible: boolean } } } }) => [m.imm.layout.left.visible, m.imm.layout.right.visible];

  it("opens on the theme's arrangement until the user arranges the zones", async () => {
    h.theme = { immersive: "player-only" };
    const m = await import("./immersive.svelte");
    await m.initImmersive();
    await m.openImmersive();
    expect(zones(m)).toEqual([false, false]);
    await m.closeImmersive();
    h.theme = { immersive: "library-player" };
    await m.openImmersive();
    expect(zones(m)).toEqual([true, false]);
    m.toggleZone("right"); // the user's own arrangement from now on
    await m.closeImmersive();
    h.theme = { immersive: "player-only" };
    await m.openImmersive();
    expect(zones(m)).toEqual([true, true]);
  });

  it("keeps an arrangement saved earlier, whatever the theme", async () => {
    h.saved.set("immersive.layout", JSON.stringify(immersiveLayout("player-only")));
    h.theme = { immersive: "three" };
    const m = await import("./immersive.svelte");
    await m.initImmersive();
    await m.openImmersive();
    expect(zones(m)).toEqual([false, false]);
  });

  it("follows the theme again after « Disposition par défaut », and still after a restart", async () => {
    h.saved.set("immersive.layout", JSON.stringify(immersiveLayout("player-only")));
    h.theme = { immersive: "player-lyrics" };
    const m = await import("./immersive.svelte");
    await m.initImmersive();
    await m.resetLayout();
    expect(zones(m)).toEqual([false, true]);
    vi.resetModules();
    h.theme = { immersive: "three" };
    const again = await import("./immersive.svelte");
    await again.initImmersive();
    await again.openImmersive();
    expect(zones(again)).toEqual([true, true]);
  });
});
