import { invoke } from "@tauri-apps/api/core";

export const ui = $state({
  queueOpen: false,
  lyricsOpen: false,
  perfOpen: false,
  /** Rust opens the window (or brings it forward): it lets one request through at a time. */
  openMini: () => invoke<void>("open_mini"),
});
