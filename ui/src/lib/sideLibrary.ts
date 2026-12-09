import type { Group, Playlist } from "./library.svelte";

/** What the library under the navigation of the Ondify shell shows (`SideLibrary.svelte`). */
export type SideFilter = "all" | "playlists" | "artists" | "genres";
export const SIDE_FILTERS: { id: SideFilter; label: string }[] = [
  { id: "all", label: "Tout" },
  { id: "playlists", label: "Playlists" },
  { id: "artists", label: "Artistes" },
  { id: "genres", label: "Genres" },
];

export interface SideRow { kind: "playlist" | "artist" | "genre"; label: string; meta: string; cover: string | null; round: boolean; playlistId?: number }

const ALL_MAX = 12; // « Tout » is a shortcut, not the whole library: each filter lists everything
const titles = (n: number) => `${n} titre${n > 1 ? "s" : ""}`;

const ofPlaylist = (p: Playlist): SideRow => ({ kind: "playlist", label: p.name, meta: p.smart ? "Playlist intelligente" : `Playlist · ${titles(p.tracks)}`, cover: p.cover, round: false, playlistId: p.id });
const ofGroup = (kind: "artist" | "genre") => (g: Group): SideRow => ({ kind, label: g.name, meta: `${kind === "artist" ? "Artiste" : "Genre"} · ${titles(g.tracks)}`, cover: g.cover, round: kind === "artist" });

/** The rows of one filter: « Tout » gives the playlists, then the artists and genres with the most tracks. */
export function sideRows(filter: SideFilter, d: { playlists: Playlist[]; artists: Group[]; genres: Group[] }): SideRow[] {
  if (filter === "playlists") return d.playlists.map(ofPlaylist);
  if (filter === "artists") return d.artists.map(ofGroup("artist"));
  if (filter === "genres") return d.genres.map(ofGroup("genre"));
  const groups = [...d.artists.map((g) => [g, ofGroup("artist")(g)] as const), ...d.genres.map((g) => [g, ofGroup("genre")(g)] as const)];
  return [...d.playlists.map(ofPlaylist), ...groups.sort((a, b) => b[0].tracks - a[0].tracks).map(([, r]) => r)].slice(0, ALL_MAX);
}
