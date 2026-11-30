import { STATUS_LABEL, type Job } from "./downloads.svelte";
import { formatBytes, formatTime } from "./format";

const RUNNING = ["analyzing", "downloading", "verifying"];

/** « 2 en cours · 3 en attente · 1 en pause — jusqu'à 3 à la fois ». */
export function queueSummary(jobs: Pick<Job, "status">[], parallel: number): string {
  const count = (f: (s: string) => boolean) => jobs.filter((j) => f(j.status)).length;
  const parts = [
    [count((s) => RUNNING.includes(s)), "en cours"],
    [count((s) => s === "queued"), "en attente"],
    [count((s) => s === "paused"), "en pause"],
  ].filter(([n]) => n);
  if (!parts.length) return "Rien en cours.";
  return `${parts.map(([n, label]) => `${n} ${label}`).join(" · ")} — ${parallel > 1 ? `jusqu'à ${parallel}` : "1"} à la fois`;
}

/** State of one job. Sizes, speed and remaining time appear only when yt-dlp reported them. */
export function progressLine(j: Job): string {
  const parts = [STATUS_LABEL[j.status]];
  if (j.format) parts.push(j.format);
  if (j.status === "downloading") {
    const total = formatBytes(j.size);
    if (total) parts.push(`${formatBytes((j.size * j.progress) / 100) || "0 Ko"} sur ${total}`);
    const speed = formatBytes(j.speed);
    if (speed) parts.push(`${speed}/s`);
    if (speed && j.eta > 0 && Number.isFinite(j.eta)) parts.push(`reste ${formatTime(j.eta)}`);
  }
  return parts.join(" · ");
}
