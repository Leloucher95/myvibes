import { invoke } from "@tauri-apps/api/core";
import { on, player, type QueueItem } from "./api";
import { toast } from "./toast.svelte";

export interface Track {
  id: number;
  path: string;
  title: string;
  artist: string;
  album: string;
  albumArtist: string | null;
  genre: string | null;
  year: number | null;
  trackNo: number | null;
  discNo: number | null;
  duration: number;
  codec: string | null;
  sampleRate: number | null;
  bitDepth: number | null;
  channels: number | null;
  bitrate: number | null;
  cover: string | null;
  missing: boolean;
  favorite: boolean;
  plays: number;
  addedAt: number;
  /** Integrated loudness measured by Myvibes (LUFS); null until the file is measured. */
  loudness: number | null;
  /** Highest sample measured (1 = full scale). */
  peak: number | null;
}

export interface Album { album: string; artist: string; year: number | null; cover: string | null; tracks: number; duration: number }
export interface Group { name: string; tracks: number; albums: number; cover: string | null }
export interface Folder { id: number; path: string; tracks: number; exists: boolean }

export interface Rule { field: string; op: string; value: string | number }
export interface Rules { match: "all" | "any"; rules: Rule[]; sort: string; limit: number | null }
export interface Playlist { id: number; name: string; smart: Rules | null; tracks: number; duration: number; cover: string | null }

export interface TrackFilter {
  query?: string;
  artist?: string;
  album?: string;
  albumArtist?: string;
  genre?: string;
  favorites?: boolean;
  includeMissing?: boolean;
}

export interface Stats {
  plays: number;
  listened: number;
  topTracks: [Track, number][];
  topArtists: [string, number, number][];
  timeline: [string, number][];
  libraryTracks: number;
  libraryDuration: number;
}

/** One of the day's mixes: a genre family the listener plays most, renewed each day. */
export interface Mix { key: string; label: string; artists: string[]; tracks: Track[] }

export interface Play { playedAt: number; listened: number; track: Track }
export interface ScanReport { scanned: number; added: number; updated: number; moved: number; missing: number; errors: string[] }

export const lib = {
  tracks: (filter: TrackFilter = {}) => invoke<Track[]>("library_tracks", { filter }),
  track: (id: number) => invoke<Track | null>("library_track", { id }),
  albums: () => invoke<Album[]>("library_albums"),
  groups: (by: "artist" | "genre" | "year") => invoke<Group[]>("library_groups", { by }),
  mixes: () => invoke<Mix[]>("library_mixes"),
  setFavorite: (id: number, on: boolean) => invoke<void>("library_set_favorite", { id, on }).then(() => void libState.favorites++),
  updateTrack: (id: number, patch: Partial<Track>) => invoke<void>("library_update_track", { id, patch }),
  folders: () => invoke<Folder[]>("library_folders"),
  addFolder: (path: string) => invoke<void>("library_add_folder", { path }),
  removeFolder: (id: number) => invoke<void>("library_remove_folder", { id }),
  scan: () => invoke<boolean>("library_scan"),
  history: (limit = 50) => invoke<Play[]>("library_history", { limit }),
  stats: (period: string) => invoke<Stats>("library_stats", { period }),
  playlists: () => invoke<Playlist[]>("playlist_list"),
  createPlaylist: (name: string, rules: Rules | null = null) => invoke<number>("playlist_create", { name, rules }),
  updatePlaylist: (id: number, name: string, rules: Rules | null) => invoke<void>("playlist_update", { id, name, rules }),
  deletePlaylist: (id: number) => invoke<void>("playlist_delete", { id }),
  playlistTracks: (id: number) => invoke<Track[]>("playlist_tracks", { id }),
  /** Resolves to how many tracks entered the playlist: one already there is not added again. */
  addToPlaylist: (id: number, trackIds: number[]) => invoke<number>("playlist_add", { id, trackIds }),
  setPlaylistOrder: (id: number, trackIds: number[]) => invoke<void>("playlist_set_order", { id, trackIds }),
};

export const toItem = (t: Track): QueueItem => ({
  trackId: t.id,
  path: t.path,
  title: t.title,
  artist: t.artist,
  album: t.album,
  duration: t.duration,
  cover: t.cover,
});

/** Plays a list from one of its tracks; the files that are gone are left out. */
/** The tracks played last, the most recent first, each once. */
export async function recentTracks(limit: number): Promise<Track[]> {
  const seen = new Set<number>();
  return (await lib.history(40)).filter((p) => !seen.has(p.track.id) && seen.add(p.track.id)).slice(0, limit).map((p) => p.track);
}

export function playFrom(list: Track[], track: Track) {
  const playable = list.filter((t) => !t.missing);
  const start = playable.indexOf(track);
  if (start < 0) return toast("Ce fichier est introuvable sur le disque.", "error");
  player({ type: "setQueue", items: playable.map(toItem), start, play: true });
}

/** Bumped whenever the library changes, so views know to reload. */
export const libState = $state({
  version: 0,
  /** Bumped when a favourite changes, for what shows one apart from the lists (the heart of the player bar). */
  favorites: 0,
  scanning: false,
  scanDone: 0,
  scanTotal: 0,
  scanCurrent: "",
  playlists: [] as Playlist[],
});

export async function refreshPlaylists() {
  libState.playlists = await lib.playlists();
}

export async function initLibrary() {
  await on<{ done: number; total: number; current: string }>("library://scan", (p) => {
    libState.scanning = true;
    libState.scanDone = p.done;
    libState.scanTotal = p.total;
    libState.scanCurrent = p.current;
  });
  await on<ScanReport>("library://scanned", (r) => {
    if (r.added || r.moved || r.missing) {
      const parts = [r.added && `${r.added} ajouté(s)`, r.moved && `${r.moved} déplacé(s)`, r.missing && `${r.missing} introuvable(s)`];
      toast(`Bibliothèque à jour : ${parts.filter(Boolean).join(", ")}.`, "success");
    }
    if (r.errors.length) toast(`${r.errors.length} fichier(s) illisible(s) — détails dans le journal.`, "error", 8000);
  });
  await on("library://changed", () => {
    libState.scanning = false;
    libState.version++;
    refreshPlaylists();
  });
  await on("library://played", () => libState.version++);
  await refreshPlaylists();
}
