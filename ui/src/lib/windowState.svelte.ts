import { getCurrentWindow } from "@tauri-apps/api/window";

/**
 * Whether the window is out of sight. WebView2 does not always fire `visibilitychange` when the
 * window is minimised (wry skips SIZE_MINIMIZED), so the native minimised state is tracked too:
 * backgrounds and measurements stop costing anything while nobody can see them.
 */
export const win = $state({ hidden: document.hidden });

let minimized = false;

export function initWindowState() {
  const update = () => (win.hidden = document.hidden || minimized);
  document.addEventListener("visibilitychange", update);
  try {
    const w = getCurrentWindow();
    w.onResized(async () => {
      minimized = await w.isMinimized();
      update();
    });
  } catch {
    /* browser preview: visibilitychange only */
  }
}
