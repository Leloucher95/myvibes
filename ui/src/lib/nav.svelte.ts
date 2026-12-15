import type { SettingsTab } from "./settingsNav";
import type { TrackFilter } from "./library.svelte";

export type View = "home" | "library" | "playlists" | "favorites" | "downloads" | "studio" | "settings";
/** A page of the library: the tracks of an album, an artist or a genre. */
export interface LibraryDetail { title: string; sub: string; filter: TrackFilter }

export const nav = $state<{ view: View; playlistId: number | null; settingsTab: SettingsTab; settingsTarget: string | null; settingsVisit: number; libraryQuery: string; libraryDetail: LibraryDetail | null }>({
  view: "home",
  playlistId: null,
  settingsTab: "appearance",
  /** `id` of a control the settings page scrolls to once, then forgets. */
  settingsTarget: null,
  /** Counts the requests to show a settings screen (even the one already open). */
  settingsVisit: 0,
  /** The search of the library, and the page of it that is open (shared with the Ondify shell's search field and side bar). */
  libraryQuery: "",
  libraryDetail: null,
});

/** Goes to a view, on its first page and with no search (as the library always opened). */
export function go(view: View, playlistId: number | null = null) {
  nav.view = view;
  nav.playlistId = playlistId;
  nav.libraryQuery = "";
  nav.libraryDetail = null;
}

/** Opens the page of an artist or a genre in the library. */
export function openLibrary(detail: LibraryDetail) {
  go("library");
  nav.libraryDetail = detail;
}

/** Searches the whole library from anywhere: the library opens on its list at the first letter typed. */
export function searchLibrary(query: string) {
  if (nav.view !== "library") go("library");
  nav.libraryDetail = null;
  nav.libraryQuery = query;
}

/** Opens a settings screen, optionally on one of its controls. */
export function openSettings(tab: SettingsTab, target: string | null = null) {
  nav.settingsTab = tab;
  nav.settingsTarget = target;
  nav.settingsVisit++;
  nav.view = "settings";
}
