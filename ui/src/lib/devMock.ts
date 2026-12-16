// Dev-only: lets the UI run in a plain browser (`pnpm dev`) with sample data, to iterate on
// layout and themes without the Rust side. Never bundled in production (see main.ts).
import { mockIPC, mockWindows } from "@tauri-apps/api/mocks";
import { emit } from "@tauri-apps/api/event";

const artists = ["Nova Lane", "Les Échos", "Kiro", "Amaya", "Delta Nine"];
const albums = ["Minuit", "Horizons", "Néons", "Racines"];
const codecs = [
  { codec: "FLAC", sampleRate: 96000, bitDepth: 24, bitrate: null },
  { codec: "FLAC", sampleRate: 44100, bitDepth: 16, bitrate: null },
  { codec: "Opus", sampleRate: 48000, bitDepth: null, bitrate: 160 },
  { codec: "MP3", sampleRate: 44100, bitDepth: null, bitrate: 320 },
];

// Sample covers, drawn here: three coloured ones, one nearly grey (no accent to take from it),
// and one album without a cover. `?covers=none`: no cover at all (generated ones everywhere).
const noCovers = new URLSearchParams(location.search).get("covers") === "none";
const coverOf = (album: number) => {
  const look = [["#e4572e", "#f3a712"], ["#2a6fdb", "#19c3b1"], ["#8a8d91", "#b9bcc0"], null][album];
  if (!look || noCovers) return null;
  return `data:image/svg+xml,${encodeURIComponent(`<svg xmlns="http://www.w3.org/2000/svg" width="320" height="320"><defs><linearGradient id="g" x2="1" y2="1"><stop stop-color="${look[0]}"/><stop offset="1" stop-color="${look[1]}"/></linearGradient></defs><rect width="320" height="320" fill="url(#g)"/><circle cx="212" cy="118" r="74" fill="#ffffff" fill-opacity=".22"/><rect x="34" y="226" width="180" height="16" rx="8" fill="#000000" fill-opacity=".3"/></svg>`)}`;
};

const tracks = Array.from({ length: 240 }, (_, i) => ({
  id: i + 1,
  path: `C:\\Musique\\piste-${i + 1}.flac`,
  title: `Morceau ${i + 1}`,
  artist: artists[i % artists.length],
  album: albums[i % albums.length],
  albumArtist: null,
  genre: ["Électro", "Pop", "Jazz"][i % 3],
  year: 2015 + (i % 10),
  trackNo: (i % 12) + 1,
  discNo: 1,
  duration: 150 + ((i * 37) % 180),
  ...codecs[i % codecs.length],
  channels: i % 17 === 0 ? 6 : 2,
  cover: coverOf(i % albums.length),
  missing: i % 53 === 0,
  favorite: i % 7 === 0,
  plays: (i * 13) % 20,
  addedAt: 1_790_000_000 + i * 3600,
  // Fictional measures, for this browser preview only: the real ones are made by Rust.
  loudness: i % 4 === 3 ? null : -7 - (i % 9),
  peak: i % 4 === 3 ? null : 0.98,
}));

// A cover the base knows whose file is gone, and tracks of no album with titles a word is hard to draw from.
if (!noCovers) tracks[1].cover = "C:\\Musique\\pochette-disparue.jpg";
Object.assign(tracks[5], { title: "Sel", album: "Album inconnu", cover: null });
Object.assign(tracks[6], { title: "東京の夜", album: "Album inconnu", cover: null });

// Lyrics marks of this preview session (instrumental, chosen record), by artist|title.
const mockLyricsMarks = new Map<string, string>();

const item = (t: (typeof tracks)[number]) => ({ trackId: t.id, path: t.path, title: t.title, artist: t.artist, album: t.album, duration: t.duration, cover: t.cover });

const state = {
  status: "paused",
  position: 64,
  duration: tracks[0].duration,
  volume: 0.7,
  muted: false,
  shuffle: false,
  repeat: "off",
  index: 0,
  current: item(tracks[0]),
  deviceOk: true,
  device: null,
  gainDb: null as number | null,
};
const loudness = { enabled: false, running: false, measured: 180, pending: 58, unmeasurable: 2 };
// Two tracks with a title that says nothing, for the clean-up screen; the first one's "file" has a real title.
tracks[4].title = "AUD";
tracks[9].title = "AUD-20240131-WA0007";
const cleanupTags: Record<number, string> = { 5: "Titre lu dans le fichier" };
const titleFixes = new Map<number, string>();
const enrich = { enabled: false, running: false, pending: 37, lookedUp: 0, completed: 0 };
let queue = tracks.slice(0, 8).map(item);

const playlists = [
  { id: 1, name: "Soirée", smart: null as object | null, ids: tracks.slice(0, 12).map((t) => t.id) },
  { id: 2, name: "Hi-Res récents", smart: { match: "all", rules: [{ field: "codec", op: "is", value: "FLAC" }], sort: "added", limit: 50 }, ids: [] as number[] },
];

const settings = new Map<string, string>();
// `?theme=anime&profile=eco` opens the preview on a theme or a performance profile.
const asked = new URLSearchParams(location.search);
if (asked.has("theme")) settings.set("theme.active", asked.get("theme")!);
if (asked.has("profile")) settings.set("perf.profile", asked.get("profile")!);
// The real bundled theme files, read by Vite.
const themeFiles = import.meta.glob("../../../themes/*/theme.json", { eager: true, import: "default" }) as Record<string, object>;
// A bundled theme's own picture, served by Vite (`convertFileSrc` is the identity here).
const themeImages = import.meta.glob("../../../themes/*/*.{webp,jpg,jpeg,png,avif}", { eager: true, query: "?url", import: "default" }) as Record<string, string>;
const themes = Object.entries(themeFiles).map(([file, t]) => {
  const bg = (t as { background?: { type?: string; src?: string } }).background;
  const backgroundPath = bg?.type === "image" ? (themeImages[file.replace("theme.json", bg.src ?? "")] ?? null) : null;
  return { ...t, builtin: true, backgroundPath, fallbackPath: null };
});

const mockScenes: { id: string; name: string; kind: string; path: string; fallbackPath: string | null }[] = [
  { id: "foret-1a2b3c", name: "Forêt (exemple)", kind: "image", path: "", fallbackPath: null },
];

let analysing = false;
// Three entries of the real catalogue (their posters ship in ui/public/scenes).
const mockCatalog = [
  { id: "commons:foret-lac", name: "Lac en forêt", category: "forets", author: "BLM Oregon & Washington", license: "Public domain", licenseUrl: "", pageUrl: "https://commons.wikimedia.org/wiki/File:Lost_Lake_(33470477832).webm", posterUrl: "", height: 1080, size: 15_632_597, duration: 12, source: "Wikimedia Commons" },
  { id: "commons:recif", name: "Poissons sur un récif", category: "oceans", author: "underwatercam", license: "CC BY 3.0", licenseUrl: "", pageUrl: "https://commons.wikimedia.org/wiki/File:Tropical_Fish_Banner_Fish_on_Coral_Reef.webm", posterUrl: "", height: 1080, size: 10_400_000, duration: 13, source: "Wikimedia Commons" },
  { id: "commons:aurore", name: "Aurore boréale", category: "ciels", author: "Harriniva Hotels&Safaris", license: "CC BY 3.0", licenseUrl: "", pageUrl: "https://commons.wikimedia.org/wiki/File:Aurora_borealis_timelapse.webm", posterUrl: "", height: 1080, size: 24_800_000, duration: 128, source: "Wikimedia Commons" },
];

function handle(cmd: string, args: Record<string, unknown> = {}): unknown {
  switch (cmd) {
    case "player": {
      const c = args.cmd as { type: string; [k: string]: unknown };
      if (c.type === "toggle") state.status = state.status === "playing" ? "paused" : "playing";
      if (c.type === "volume") state.volume = c.value as number;
      if (c.type === "seek") state.position = c.secs as number;
      if (c.type === "shuffle") state.shuffle = c.on as boolean;
      if (c.type === "repeat") state.repeat = c.mode as string;
      if (c.type === "mute") state.muted = c.muted as boolean;
      if (c.type === "normalize") {
        loudness.enabled = c.on as boolean;
        loudness.running = loudness.enabled && loudness.pending > 0;
        state.gainDb = loudness.enabled ? -6.4 : null;
      }
      if (c.type === "analysis") {
        analysing = c.on as boolean;
        return null;
      }
      if (c.type === "setQueue") {
        queue = c.items as typeof queue;
        state.index = c.start as number;
        state.current = queue[state.index];
        state.duration = state.current.duration;
        state.position = 0;
        state.status = "playing";
      }
      if (c.type === "jump" || c.type === "next" || c.type === "prev") {
        const to = c.type === "jump" ? (c.index as number) : state.index + (c.type === "next" ? 1 : -1);
        if (queue[to]) {
          state.index = to;
          state.current = queue[to];
          state.duration = state.current.duration;
          state.position = 0;
        }
      }
      setTimeout(() => {
        emit("player://state", state);
        emit("player://queue", { items: queue, index: state.index });
      });
      return null;
    }
    case "library_tracks": {
      const f = (args.filter ?? {}) as { query?: string; favorites?: boolean; album?: string; artist?: string; genre?: string };
      const q = f.query?.toLowerCase() ?? "";
      return tracks.filter(
        (t) =>
          (!q || `${t.title} ${t.artist} ${t.album}`.toLowerCase().includes(q)) &&
          (!f.favorites || t.favorite) &&
          (!f.album || t.album === f.album) &&
          (!f.artist || t.artist === f.artist) &&
          (!f.genre || t.genre === f.genre),
      );
    }
    case "library_track":
      return tracks.find((t) => t.id === args.id) ?? null;
    case "library_set_favorite": {
      const t = tracks.find((x) => x.id === args.id);
      if (t) t.favorite = args.on as boolean;
      return null;
    }
    case "library_albums":
      return albums.map((a, i) => ({ album: a, artist: artists[i], year: 2020 + i, cover: coverOf(i % albums.length), tracks: 60, duration: 12000 }));
    case "library_groups":
      return (args.by === "genre" ? ["Électro", "Pop", "Jazz"] : artists).map((n, i) => ({ name: n, tracks: 48, albums: 4, cover: coverOf(i % albums.length) }));
    case "library_mixes":
      return ["Jazz", "Électro"].map((g) => ({ key: g, label: `Mix ${g}`, artists: [...new Set(tracks.filter((t) => t.genre === g).map((t) => t.artist))].slice(0, 2), tracks: tracks.filter((t) => t.genre === g).slice(0, 40) }));
    case "library_history":
      return tracks.slice(0, 10).map((t, i) => ({ playedAt: 1_795_000_000 - i * 600, listened: 120, track: t }));
    case "library_stats":
      return { plays: 87, listened: 18_400, topTracks: [], topArtists: [["Nova Lane", 30, 6000]], timeline: [], libraryTracks: tracks.length, libraryDuration: 50_000 };
    case "loudness_status":
      return { ...loudness };
    case "enrich_status":
      return { ...enrich };
    case "enrich_set":
      enrich.enabled = args.on as boolean;
      if (enrich.enabled) Object.assign(enrich, { pending: 0, lookedUp: 37, completed: 22 });
      return { ...enrich };
    case "enrich_undo": {
      const restored = enrich.completed;
      Object.assign(enrich, { enabled: false, pending: 37, lookedUp: 0, completed: 0 });
      return restored;
    }
    case "library_folders":
      return [{ id: 1, path: "C:\\Users\\Moi\\Musique", tracks: tracks.length, exists: true }];
    case "cleanup_titles":
      return {
        rows: tracks
          .filter((t) => /^AUD/.test(t.title))
          .map((t) => ({ track: t, proposal: cleanupTags[t.id] ? { title: cleanupTags[t.id], artist: t.artist, album: t.album } : null })),
        undoable: titleFixes.size,
      };
    case "cleanup_apply_titles": {
      const requests = args.requests as { id: number; title: string | null }[];
      for (const r of requests) {
        const t = tracks.find((x) => x.id === r.id)!;
        if (!titleFixes.has(t.id)) titleFixes.set(t.id, t.title);
        t.title = r.title ?? cleanupTags[t.id];
      }
      setTimeout(() => emit("library://changed"));
      return requests.length;
    }
    case "cleanup_undo_titles": {
      const n = titleFixes.size;
      for (const [id, title] of titleFixes) tracks.find((t) => t.id === id)!.title = title;
      titleFixes.clear();
      setTimeout(() => emit("library://changed"));
      return n;
    }
    case "cleanup_duplicates": {
      const present = (ids: number[]) => ids.map((id) => tracks.find((t) => t.id === id)!).filter((t) => !t.missing);
      const groups = [
        present([2, 3, 4]).map((t, i) => ({ track: { ...t, title: tracks[1].title, artist: tracks[1].artist }, size: i < 2 ? 31_457_280 : 7_340_032, copy: i < 2 ? 0 : null })),
        present([11, 12]).map((t) => ({ track: { ...t, title: tracks[10].title, artist: tracks[10].artist }, size: 9_000_000 + t.id, copy: null })),
      ];
      // A pair of identical files only counts while both are there.
      for (const g of groups) if (g.filter((t) => t.copy === 0).length < 2) for (const t of g) t.copy = null;
      setTimeout(() => emit("cleanup://progress", [2, 2]));
      return groups.filter((g) => g.length > 1).map((g) => ({ tracks: g }));
    }
    case "cleanup_trash": {
      const ids = args.ids as number[];
      for (const t of tracks) if (ids.includes(t.id)) t.missing = true;
      setTimeout(() => emit("library://changed"));
      return { trashed: ids.length, errors: [] };
    }
    case "playlist_list":
      return playlists.map((p) => ({ id: p.id, name: p.name, smart: p.smart, tracks: p.ids.length, duration: p.ids.length * 200, cover: null }));
    case "playlist_tracks": {
      const p = playlists.find((x) => x.id === args.id);
      if (p?.smart) return tracks.filter((t) => t.codec === "FLAC").slice(0, 50); // the rule of "Hi-Res récents"
      return (p?.ids ?? []).map((id) => tracks.find((t) => t.id === id));
    }
    case "playlist_create": {
      const id = Math.max(...playlists.map((p) => p.id)) + 1;
      playlists.push({ id, name: String(args.name).trim(), smart: (args.rules as object | null) ?? null, ids: [] });
      return id;
    }
    case "playlist_add": {
      const p = playlists.find((x) => x.id === args.id);
      if (!p || p.smart) throw "Une playlist intelligente se remplit d'après ses règles";
      const fresh = [...new Set(args.trackIds as number[])].filter((id) => !p.ids.includes(id));
      p.ids.push(...fresh);
      return fresh.length;
    }
    case "playlist_set_order": {
      const p = playlists.find((x) => x.id === args.id);
      if (p) p.ids = args.trackIds as number[];
      return null;
    }
    case "playlist_delete":
      playlists.splice(playlists.findIndex((p) => p.id === args.id), 1);
      return null;
    case "downloads_list":
      return [
        { id: 4, input: "Delta Nine - Horizons", mode: "immersion", status: "failed", priority: 0, title: "Horizons", artist: "Delta Nine", source: "YouTube", format: "Opus · stéréo · 138 kbps", path: null, error: "Accès refusé par le serveur (403). Mettez yt-dlp à jour puis réessayez.", note: null, progress: 0, speed: 0, eta: 0, size: 0, createdAt: 0, finishedAt: 1 },
        { id: 3, input: "Nova Lane - Minuit", mode: "immersion", status: "downloading", priority: 0, title: "Minuit", artist: "Nova Lane", source: "YouTube", format: "Opus · stéréo · 130 kbps", path: null, error: null, note: null, progress: 42, speed: 1_200_000, eta: 6, size: 4_000_000, createdAt: 0, finishedAt: null },
        { id: 2, input: "Kiro - Néons", mode: "lossless", status: "done", priority: 0, title: "Néons", artist: "Kiro", source: "SoundCloud", format: "FLAC · 16 bits / 44,1 kHz · stéréo", path: "C:\\Musique\\Kiro - Néons.flac", error: null, note: null, progress: 100, speed: 0, eta: 0, size: 30_000_000, createdAt: 0, finishedAt: 1 },
        { id: 1, input: "Amaya - Racines", mode: "lossless", status: "skipped", priority: 0, title: null, artist: null, source: null, format: null, path: null, error: "Aucune version n'atteint votre seuil minimal (sans perte) : rien ne sera téléchargé.", note: null, progress: 0, speed: 0, eta: 0, size: 0, createdAt: 0, finishedAt: 1 },
      ];
    case "audio_devices":
      return { devices: ["Haut-parleurs (Realtek)", "Casque Bluetooth"], default: "Haut-parleurs (Realtek)" };
    case "perf_sample":
      return { cpuPercent: 3.2, memoryMb: 210, processes: 6 };
    case "scenes_list":
      return mockScenes;
    case "scenes_catalog":
      return mockCatalog.map((s) => ({ ...s, installed: mockScenes.some((m) => m.id === s.id.replace(":", "-")) }));
    case "scene_key_status": {
      const key = settings.get("scenes.pixabayKey") ?? "";
      return [key !== "", key.slice(-4)];
    }
    case "scene_search":
      if (!settings.get("scenes.pixabayKey")) throw "Ajoutez d'abord votre clé Pixabay : sans clé, seul le catalogue fourni est disponible.";
      return { total: 2, cached: false, scenes: [1, 2].map((n) => ({ id: `pixabay:${n}`, name: `${args.query} ${n}`, category: null, author: "Auteur fictif", license: "Licence de contenu Pixabay", licenseUrl: "", pageUrl: "https://pixabay.com/videos/", posterUrl: "", height: 1080, size: 9_000_000 * n, duration: 14, source: "Pixabay", installed: false })) };
    case "scene_download": {
      const r = mockCatalog.find((s) => s.id === args.id);
      const s = { id: String(args.id).replace(":", "-"), name: r?.name ?? "Scène Pixabay", kind: "video", path: "C:/fictif/media.webm", fallbackPath: null, credit: { source: r?.source ?? "Pixabay", author: r?.author ?? "Auteur fictif", license: r?.license ?? "Licence de contenu Pixabay", licenseUrl: "", pageUrl: "" }, remoteId: String(args.id) };
      mockScenes.push(s);
      return s;
    }
    case "scene_add": {
      const s = { id: `scene-${mockScenes.length + 1}`, name: String(args.path).split(/[\\/]/).pop() ?? "Scène", kind: /\.(mp4|webm)$/i.test(String(args.path)) ? "video" : "image", path: String(args.path), fallbackPath: null };
      mockScenes.push(s);
      return s;
    }
    case "scene_set_fallback":
      return mockScenes.find((s) => s.id === args.id);
    case "scene_delete":
      mockScenes.splice(mockScenes.findIndex((s) => s.id === args.id), 1);
      return null;
    case "themes_list":
      return themes;
    case "open_mini":
      return null; // no second window in the browser preview: open /?mini instead
    case "downloads_tools":
      return { ready: true, ytdlp: "2026.11.23", ffmpeg: true, ffprobe: true, deno: true, ownCopy: true, installing: false, updating: false, checkedAt: Math.floor(Date.now() / 1000) - 3 * 3600 };
    case "lyrics_get": {
      // « Morceau 4 » : nothing anywhere (with the report); « Morceau 8 » : a probable match to confirm.
      const t = String(args.title);
      const report = { steps: [{ source: "lrc", query: "piste.lrc", results: 0 }, { source: "tags", query: "", results: 0 }], artist: String(args.artist), title: t, album: String(args.album), duration: Number(args.duration), corrected: false, provider: "LRCLIB", providerNote: "Base libre et gratuite, alimentée par ses utilisateurs, sans clé ni compte.", reason: null as string | null, retryAfter: null, error: null, cached: false };
      const key = `${args.artist}|${t}`;
      if (mockLyricsMarks.get(key) === "instrumental") return { lyrics: { synced: [], plain: null, source: "marqué par vous", confidence: null, lrclibId: null, instrumental: true }, probable: null, report: { ...report, reason: "instrumental" } };
      if (mockLyricsMarks.get(key) === "chosen") return { lyrics: { synced: [[0, "Paroles choisies à la main"], [5, "Deuxième ligne"], [64, "Ligne à 1:04"], [70, "Ligne à 1:10"]], plain: null, source: "LRCLIB", confidence: 1, lrclibId: 1, instrumental: false }, probable: null, report };
      if (/ [48]$/.test(t)) {
        if (!args.onlineOk) return { lyrics: null, probable: null, report: { ...report, reason: "onlineDisabled" } };
        const steps = [...report.steps, { source: "exact", query: `${args.artist} · ${t} · ${args.album} · ${args.duration} s`, results: 0 }, { source: "searchArtistTitle", query: `${args.artist} · ${t}`, results: t.endsWith("8") ? 2 : 0 }, { source: "searchTitle", query: t, results: 0 }, { source: "searchWords", query: `${args.artist} ${t}`.toLowerCase(), results: 0 }];
        if (t.endsWith("8")) return { lyrics: null, probable: { id: 2, trackName: `${t} (Live)`, artistName: String(args.artist), albumName: "Live", duration: Number(args.duration) + 4, synced: true, score: 0.62 }, report: { ...report, steps, reason: "versionMismatch" } };
        return { lyrics: null, probable: null, report: { ...report, steps, reason: "notFound", cached: !args.force } };
      }
      return {
        lyrics: {
          synced: [[0, "Première ligne d'exemple"], [4, "Les paroles suivent la lecture"], [8, "Cliquez une ligne pour y aller"], [12, "♪"], [64, "Ligne à 1:04"], [66, "Ligne à 1:06"], [68, "Ligne à 1:08"], [70, "Ligne à 1:10"], [72, "Ligne à 1:12"]],
          plain: null,
          source: "LRCLIB",
          confidence: 0.92,
          lrclibId: 1,
          instrumental: false,
        },
        probable: null,
        report,
      };
    }
    case "lyrics_candidates":
      return [
        { id: 1, trackName: "Morceau 1", artistName: "Nova Lane", albumName: "Minuit", duration: 150, synced: true, score: 0.92 },
        { id: 2, trackName: "Morceau 1 (Live)", artistName: "Nova Lane", albumName: "Live", duration: 171, synced: true, score: 0.58 },
        { id: 3, trackName: "Morceau 1", artistName: "Autre artiste", albumName: "", duration: 150, synced: false, score: 0.54 },
      ];
    case "lyrics_choose":
      if (args.id != null) mockLyricsMarks.set(`${args.artist}|${args.title}`, "chosen");
      return args.id == null
        ? null
        : { synced: [[0, "Paroles choisies à la main"], [5, "Deuxième ligne"], [64, "Ligne à 1:04"], [70, "Ligne à 1:10"]], plain: null, source: "LRCLIB", confidence: 1, lrclibId: args.id, instrumental: false };
    case "lyrics_instrumental":
      if (args.on) mockLyricsMarks.set(`${args.artist}|${args.title}`, "instrumental");
      else mockLyricsMarks.delete(`${args.artist}|${args.title}`);
      return null;
    case "lyrics_correct":
      return null;
    case "lyrics_import":
      throw "Import impossible dans l'aperçu du navigateur.";
    case "plugin:updater|check":
      return null;
    case "downloads_update_ytdlp":
      return "yt-dlp est déjà à jour (2026.11.23).";
    // Studio: a pretend recording of a few seconds (the real capture needs FFmpeg and Windows).
    case "studio_start": {
      const item = args.item as { artist: string; title: string };
      setTimeout(() => emit("studio://state", { phase: "recording", path: null, incomplete: false, reason: null, message: null }), 100);
      setTimeout(() => emit("studio://state", { phase: "finalizing", path: null, incomplete: false, reason: null, message: null }), 4000);
      setTimeout(() => emit("studio://state", { phase: "done", path: `C:\\Users\\vous\\Videos\\Myvibes\\${item.artist} - ${item.title}.mp4`, incomplete: false, reason: null, message: null }), 5000);
      return "C:\\Users\\vous\\Videos\\Myvibes";
    }
    case "bridge_ready":
    case "bridge_left":
    case "studio_stop":
    case "studio_reveal":
      return null;
    case "show_log":
      return "(navigateur)\Myvibes.log";
    case "app_info":
      return { version: "0.1.0-dev", dataDir: "(navigateur)", portable: false };
    case "get_setting":
      return settings.get(args.key as string) ?? null;
    case "set_setting":
      settings.set(args.key as string, args.value as string);
      return null;
    default:
      return null;
  }
}

export function installDevMock() {
  mockWindows("main");
  mockIPC((cmd, args) => handle(cmd, args as Record<string, unknown>), { shouldMockEvents: true });
  // The sample covers are data URLs already: there is no file to convert.
  (window as unknown as { __TAURI_INTERNALS__: { convertFileSrc: (p: string) => string } }).__TAURI_INTERNALS__.convertFileSrc = (p) => p;
  // Simulated ticking only exists in this browser preview; the real app gets positions from Rust.
  setInterval(() => {
    if (state.status !== "playing") return;
    state.position = Math.min(state.duration, state.position + 0.25);
    emit("player://state", state);
  }, 250);
  // Fictional analysis frames, for this browser preview only: the real ones are measured by Rust.
  let n = 0;
  setInterval(() => {
    if (!analysing) return;
    if (state.status !== "playing") return void emit("player://analysis", null);
    n += 1;
    const beat = Math.max(0, Math.sin(n / 4)) ** 4;
    const bands = Array.from({ length: 48 }, (_, i) => Math.max(0, Math.min(1, 0.55 - i / 90 + 0.3 * Math.sin(n / 6 + i / 3) * Math.sin(n / 17 + i / 9) + (i < 8 ? beat * 0.4 : 0))));
    const wave = Array.from({ length: 128 }, (_, i) => 0.5 * Math.sin(i / 6 + n / 2) * (0.4 + beat * 0.6) + 0.15 * Math.sin(i / 1.7 + n));
    const mean = (a: number[]) => a.reduce((x, y) => x + y, 0) / a.length;
    emit("player://analysis", { bands, wave, level: 0.55 + beat * 0.3, peak: 0.7 + beat * 0.25, bass: mean(bands.slice(0, 14)), mid: mean(bands.slice(14, 37)), treble: mean(bands.slice(37)) });
  }, 33);
  console.info("[myvibes] aperçu navigateur : données fictives");
}
