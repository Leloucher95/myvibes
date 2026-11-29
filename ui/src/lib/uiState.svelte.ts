import { WebviewWindow } from "@tauri-apps/api/webviewWindow";

export const ui = $state({
  queueOpen: false,
  lyricsOpen: false,
  perfOpen: false,
  async openMini() {
    const existing = await WebviewWindow.getByLabel("mini");
    if (existing) {
      await existing.show();
      await existing.setFocus();
      return;
    }
    new WebviewWindow("mini", {
      url: "index.html?mini=1",
      title: "Myvibes — mini-lecteur",
      width: 380,
      height: 112,
      resizable: false,
      decorations: false,
      alwaysOnTop: true,
    });
  },
});
