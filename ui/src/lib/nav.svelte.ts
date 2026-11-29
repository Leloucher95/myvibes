export type View = "home" | "library" | "playlists" | "favorites" | "downloads" | "settings";

export const nav = $state<{ view: View; playlistId: number | null }>({ view: "home", playlistId: null });

export function go(view: View, playlistId: number | null = null) {
  nav.view = view;
  nav.playlistId = playlistId;
}
