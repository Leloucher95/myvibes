import type { SettingsTab } from "./settingsNav";

export type View = "home" | "library" | "playlists" | "favorites" | "downloads" | "settings";

export const nav = $state<{ view: View; playlistId: number | null; settingsTab: SettingsTab; settingsTarget: string | null; settingsVisit: number }>({
  view: "home",
  playlistId: null,
  settingsTab: "appearance",
  /** `id` of a control the settings page scrolls to once, then forgets. */
  settingsTarget: null,
  /** Counts the requests to show a settings screen (even the one already open). */
  settingsVisit: 0,
});

export function go(view: View, playlistId: number | null = null) {
  nav.view = view;
  nav.playlistId = playlistId;
}

/** Opens a settings screen, optionally on one of its controls. */
export function openSettings(tab: SettingsTab, target: string | null = null) {
  nav.settingsTab = tab;
  nav.settingsTarget = target;
  nav.settingsVisit++;
  nav.view = "settings";
}
