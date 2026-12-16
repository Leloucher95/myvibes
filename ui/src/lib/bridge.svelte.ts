import { invoke } from "@tauri-apps/api/core";
import { on, type QueueItem } from "./api";
import { imm, openImmersive, closeImmersive } from "./immersive.svelte";
import { look, setTheme } from "./appearance.svelte";

/**
 * MyVibes Studio (a separate application) films the immersive mode through the local bridge
 * (`bridge.rs`). Rust has already put the track alone in the queue, paused at 0:00, and puts the
 * queue back at the end; the interface only shows the full screen, in the theme asked for.
 */
export const bridge = $state({ filming: false });

/** The active theme before the one asked for the video, shown again afterwards (never saved). */
let previousTheme: string | null = null;

const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));

async function begin(themeId: string | null) {
  bridge.filming = true;
  if (themeId && themeId !== look.activeId) {
    if (!look.themes.some((t) => t.id === themeId)) throw new Error(`Thème inconnu : ${themeId}`);
    previousTheme = look.activeId;
    await setTheme(themeId, false);
  }
  await openImmersive();
  // Fonts, cover and lyrics drawn before the first frame is taken.
  await document.fonts.ready;
  await sleep(1500);
  if (!imm.open) throw new Error("Le mode plein écran a été quitté avant le début de l'enregistrement.");
}

async function end() {
  if (!bridge.filming) return;
  bridge.filming = false;
  await closeImmersive();
  if (previousTheme !== null) {
    await setTheme(previousTheme, false);
    previousTheme = null;
  }
}

/** The full screen was left or hidden while Studio films it: Studio marks its video incomplete. */
export function bridgeLeft(reason: string) {
  if (bridge.filming) invoke("bridge_left", { reason }).catch(() => {});
}

export async function initBridge() {
  // After a reload of the interface, a session Studio still holds would film whatever comes next.
  invoke("bridge_left", { reason: "l'interface de MyVibes a été rechargée" }).catch(() => {});
  await on<{ phase: "begin" | "end"; item?: QueueItem; theme?: string | null }>("bridge://session", async (e) => {
    if (e.phase === "end") return end();
    try {
      await begin(e.theme ?? null);
      await invoke("bridge_ready", { error: null });
    } catch (err) {
      await end();
      await invoke("bridge_ready", { error: err instanceof Error ? err.message : String(err) });
    }
  });
  // Hidden, the WebView stops drawing: the video would freeze.
  document.addEventListener("visibilitychange", () => {
    if (document.hidden) bridgeLeft("la fenêtre de MyVibes a été réduite ou masquée");
  });
}
