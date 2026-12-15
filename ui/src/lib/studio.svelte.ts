import { invoke } from "@tauri-apps/api/core";
import { on, player, type QueueItem, type Repeat } from "./api";
import { ps, queue } from "./player.svelte";
import { imm, openImmersive, closeImmersive } from "./immersive.svelte";

/** Studio: records the immersive mode, as it is, into a video (Rust drives the capture, `studio.rs`). */
export type Phase = "idle" | "countdown" | "preparing" | "recording" | "finalizing" | "done" | "error";

/** Same names as `studio::quality` in Rust. */
export const QUALITIES = [
  { value: "performance", label: "Performance — 720p, 30 images/s" },
  { value: "balanced", label: "Équilibré — 1080p, 30 images/s" },
  { value: "quality", label: "Qualité — 1080p, 60 images/s" },
  { value: "native", label: "Format natif de l'écran — 30 images/s" },
];

const LABELS: Record<Phase, string> = {
  idle: "Prêt",
  countdown: "Compte à rebours",
  preparing: "Préparation du plein écran…",
  recording: "Enregistrement en cours",
  finalizing: "Finalisation de la vidéo…",
  done: "Terminé",
  error: "Erreur",
};
export const phaseLabel = (p: Phase) => LABELS[p];
/** A recording is under way (no second one, no other change of the queue). */
export const busy = (p: Phase) => p !== "idle" && p !== "done" && p !== "error";
/** The full screen is shown for the camera: nothing else may be drawn over it. */
export const filming = (p: Phase) => p === "preparing" || p === "recording";

export const studio = $state({
  phase: "idle" as Phase,
  count: 0,
  folder: "",
  path: null as string | null,
  incomplete: false,
  reason: null as string | null,
  message: "",
});

interface StudioEvent { phase: "recording" | "finalizing" | "done" | "error"; path: string | null; incomplete: boolean; reason: string | null; message: string | null }

/** What played before the recording, put back (paused) afterwards. */
let saved: { items: QueueItem[]; index: number | null; position: number; repeat: Repeat } | null = null;

const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));

export async function record(item: QueueItem, opts: { quality: string; dest: string; countdown: boolean }) {
  if (busy(studio.phase)) return;
  Object.assign(studio, { path: null, incomplete: false, reason: null, message: "" });
  if (opts.countdown) {
    studio.phase = "countdown";
    for (let n = 3; n > 0; n--) {
      studio.count = n;
      await sleep(1000);
      if (studio.phase !== "countdown") return; // cancelled
    }
  }
  studio.phase = "preparing";
  saved = { items: [...queue.items], index: queue.index, position: ps.position, repeat: ps.repeat };
  await player({ type: "repeat", mode: "off" });
  await player({ type: "setQueue", items: [item], start: 0, play: false, position: 0 });
  await openImmersive();
  // The full screen is drawn, with its fonts, cover and lyrics, before the first frame is taken.
  await document.fonts.ready;
  await sleep(1500);
  if (!imm.open) return fail("Le mode plein écran a été quitté avant le début de l'enregistrement.");
  try {
    studio.folder = await invoke<string>("studio_start", { item, quality: opts.quality, dest: opts.dest || null });
  } catch (e) {
    fail(String(e));
  }
}

export function cancelCountdown() {
  if (studio.phase === "countdown") studio.phase = "idle";
}

/** Ends the recording now; Rust keeps the file and marks it incomplete. */
export function stopRecording(reason: string) {
  if (studio.phase === "recording") invoke("studio_stop", { reason }).catch(() => {});
}

function fail(message: string) {
  studio.phase = "error";
  studio.message = message;
  void leave();
}

/** Back from the full screen, and the listener's queue back where it was. */
async function leave() {
  await closeImmersive();
  const s = saved;
  saved = null;
  if (!s) return;
  if (s.items.length) await player({ type: "setQueue", items: s.items, start: s.index ?? 0, play: false, position: s.position });
  else await player({ type: "stop" });
  await player({ type: "repeat", mode: s.repeat });
}

export async function initStudio() {
  // A recording that outlived a reload of the interface would film whatever is shown next: end it.
  invoke("studio_stop", { reason: "l'interface a été rechargée" }).catch(() => {});
  await on<StudioEvent>("studio://state", (e) => {
    if (e.phase === "recording") studio.phase = "recording";
    else if (e.phase === "finalizing") {
      studio.phase = "finalizing";
      void leave();
    } else if (e.phase === "done") {
      Object.assign(studio, { phase: "done", path: e.path, incomplete: e.incomplete, reason: e.reason });
      void leave();
    } else fail(e.message ?? "Erreur inconnue.");
  });
  // Hidden, the WebView stops drawing: the video would freeze.
  document.addEventListener("visibilitychange", () => {
    if (document.hidden) stopRecording("la fenêtre a été réduite ou masquée");
  });
}
