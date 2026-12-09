import { player } from "./api";
import { ps } from "./player.svelte";
import { ui } from "./uiState.svelte";
import { imm, openImmersive, closeImmersive } from "./immersive.svelte";

export function typing(e: KeyboardEvent) {
  const t = e.target as HTMLElement | null;
  return !!t && (t.isContentEditable || ["INPUT", "TEXTAREA", "SELECT"].includes(t.tagName));
}

/** Global playback shortcuts. Ignored while typing or when a focused control handles the key. */
export function handleShortcut(e: KeyboardEvent) {
  if (typing(e) || e.defaultPrevented) return;
  const ctrl = e.ctrlKey || e.metaKey;
  if (e.key === "F11") {
    e.preventDefault();
    if (e.repeat) return;
    if (imm.open) closeImmersive();
    else openImmersive();
    return;
  }
  if (ctrl && e.shiftKey && e.key.toLowerCase() === "m") {
    e.preventDefault();
    ui.perfOpen = !ui.perfOpen;
    return;
  }
  if (e.code === "Space" && !(e.target instanceof HTMLButtonElement)) {
    e.preventDefault();
    player({ type: "toggle" });
  } else if (ctrl && e.key === "ArrowRight") {
    e.preventDefault();
    player({ type: "next" });
  } else if (ctrl && e.key === "ArrowLeft") {
    e.preventDefault();
    player({ type: "prev" });
  } else if (ctrl && (e.key === "ArrowUp" || e.key === "ArrowDown")) {
    e.preventDefault();
    const v = Math.min(1, Math.max(0, ps.volume + (e.key === "ArrowUp" ? 0.05 : -0.05)));
    player({ type: "volume", value: v });
  } else if (e.shiftKey && (e.key === "ArrowRight" || e.key === "ArrowLeft")) {
    e.preventDefault();
    player({ type: "seekBy", secs: e.key === "ArrowRight" ? 10 : -10 });
  }
}
