import { invoke } from "@tauri-apps/api/core";
import { on, getSetting, setSetting } from "./api";
import { toast } from "./toast.svelte";

export type Mode = "immersion" | "lossless" | "hauteQualite" | "manuel";
export const MODES: { id: Mode; label: string; help: string }[] = [
  { id: "immersion", label: "Immersion maximale", help: "Flux réellement spatiaux d'abord, puis la meilleure qualité disponible" },
  { id: "lossless", label: "Sans perte", help: "FLAC, ALAC, WAV d'abord — jamais de fausse conversion" },
  { id: "hauteQualite", label: "Haute qualité", help: "Meilleur flux natif, sans réencodage, stéréo de préférence" },
  { id: "manuel", label: "Manuel", help: "Vous choisissez parmi toutes les versions trouvées" },
];

export const FLOORS = [
  { value: "0", label: "Aucun minimum" },
  { value: "2", label: "Qualité standard (≥ 96 kbps)" },
  { value: "3", label: "Sans perte uniquement" },
  { value: "4", label: "Hi-Res sans perte uniquement" },
];

export interface FormatClass { formatId: string; codec: string; channels: number; quality: number; spatial: number; lossless: boolean; label: string; size: number; original: boolean }
export interface Version {
  url: string;
  source: string;
  title: string;
  uploader: string;
  duration: number;
  meta: { artist: string; title: string; album: string; trackNo: number; year: string };
  formats: FormatClass[];
  claims: string[];
  declared: string[];
  flags: string[];
  license: string;
  fmt: number | null;
  spatial: number;
  altered: boolean;
  eligible: boolean;
  excluded: string | null;
  score: number;
  remark: string;
  inLibrary: [number, number] | null;
}
export interface Analysis { versions: Version[]; best: number | null; reason: string; analysed: number }

export type JobStatus = "queued" | "analyzing" | "downloading" | "verifying" | "paused" | "done" | "skipped" | "failed" | "canceled";
export interface Job {
  id: number;
  input: string;
  mode: Mode;
  status: JobStatus;
  priority: number;
  title: string | null;
  artist: string | null;
  source: string | null;
  format: string | null;
  path: string | null;
  error: string | null;
  note: string | null;
  progress: number;
  speed: number;
  eta: number;
  size: number;
  createdAt: number;
  finishedAt: number | null;
}
export interface ToolsStatus {
  ready: boolean;
  ytdlp: string | null;
  ffmpeg: boolean;
  ffprobe: boolean;
  deno: boolean;
  ownCopy: boolean;
  installing: boolean;
  updating: boolean;
  /** Last yt-dlp update check, Unix seconds. */
  checkedAt: number | null;
}

export const dl = {
  search: (query: string, mode: Mode) => invoke<Analysis>("downloads_search", { query, mode }),
  enqueue: (req: { input: string; mode: Mode; version?: Version | null; priority?: number; wholePlaylist?: boolean }) =>
    invoke<number[]>("downloads_enqueue", { req }),
  list: () => invoke<Job[]>("downloads_list"),
  action: (id: number, action: "pause" | "resume" | "cancel" | "retry" | "remove" | "up" | "down") => invoke<void>("downloads_action", { id, action }),
  clearFinished: () => invoke<void>("downloads_clear_finished"),
  tools: () => invoke<ToolsStatus>("downloads_tools"),
  installTools: () => invoke<void>("downloads_install_tools"),
  updateYtdlp: () => invoke<string>("downloads_update_ytdlp"),
};

export const STATUS_LABEL: Record<JobStatus, string> = {
  queued: "En attente",
  analyzing: "Analyse",
  downloading: "Téléchargement",
  verifying: "Vérification",
  paused: "En pause",
  done: "Terminé",
  skipped: "Ignoré",
  failed: "Échec",
  canceled: "Annulé",
};

export const dlState = $state({
  jobs: [] as Job[],
  analysisStep: "",
  toolsProgress: null as null | { what: string; done: number; total: number },
  tools: null as ToolsStatus | null,
});

export async function refreshTools() {
  dlState.tools = await dl.tools();
}

/** Errors that a newer yt-dlp usually fixes (messages written by the Rust side, classify.rs). */
export const needsYtdlpUpdate = (j: Job) => j.status === "failed" && /yt-dlp à jour/.test(j.error ?? "");

/** Updates yt-dlp (shared by the Downloads screen and the settings). Returns false on failure. */
export async function updateYtdlp(): Promise<boolean> {
  try {
    toast(await dl.updateYtdlp(), "success");
    return true;
  } catch (e) {
    toast(String(e), "error", 10000);
    return false;
  } finally {
    await refreshTools();
  }
}

export const chosen = (v: Version) => (v.fmt !== null ? v.formats[v.fmt] : null);

export async function initDownloads() {
  dlState.jobs = await dl.list();
  await on<Job[]>("downloads://jobs", (j) => (dlState.jobs = j));
  await on<string>("downloads://analysis", (s) => (dlState.analysisStep = s));
  await on<[string, number, number]>("downloads://tools-progress", ([what, done, total]) => (dlState.toolsProgress = { what, done, total }));
  // Emitted when yt-dlp starts or ends an update (message only for the automatic daily one).
  await on<string | null>("downloads://tools-changed", (msg) => {
    refreshTools();
    if (msg) toast(msg, "success", 7000);
  });
  await on<[number, string, string, string]>("downloads://done", ([, artist, title, format]) => toast(`Téléchargé : ${artist} — ${title} · ${format}`, "success", 7000));
}

/** Download preferences, persisted in the settings table (read by the Rust side for every job). */
export const dlPrefs = $state({
  dest: "",
  parallel: "2",
  floor: "0",
  include8d: true,
  soundcloud: true,
  candidates: "4",
  autoStart: true,
  warningAccepted: false,
  loaded: false,
});

export async function loadPrefs() {
  const g = async (k: string) => getSetting(`downloads.${k}`);
  const flag = (v: string | null, d: boolean) => (v === null ? d : v === "1");
  dlPrefs.dest = (await g("dest")) ?? "";
  dlPrefs.parallel = (await g("parallel")) ?? "2";
  dlPrefs.floor = (await g("floor")) ?? "0";
  dlPrefs.include8d = flag(await g("include8d"), true);
  dlPrefs.soundcloud = flag(await g("soundcloud"), true);
  dlPrefs.candidates = (await g("candidates")) ?? "4";
  dlPrefs.autoStart = flag(await g("autoStart"), true);
  dlPrefs.warningAccepted = flag(await g("warningAccepted"), false);
  dlPrefs.loaded = true;
}

export async function savePref(key: keyof typeof dlPrefs, value: string | boolean) {
  (dlPrefs as Record<string, unknown>)[key] = value;
  await setSetting(`downloads.${key}`, typeof value === "boolean" ? (value ? "1" : "0") : value);
}
