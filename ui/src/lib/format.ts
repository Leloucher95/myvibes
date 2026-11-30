export function formatTime(secs: number): string {
  if (!Number.isFinite(secs) || secs < 0) secs = 0;
  const s = Math.floor(secs);
  const h = Math.floor(s / 3600);
  const m = Math.floor((s % 3600) / 60);
  const r = String(s % 60).padStart(2, "0");
  return h > 0 ? `${h}:${String(m).padStart(2, "0")}:${r}` : `${m}:${r}`;
}

/** « 12,4 Mo ». Empty when the size is unknown (0, negative or not a number). */
export function formatBytes(b: number): string {
  if (!Number.isFinite(b) || b <= 0) return "";
  const fr = (n: number, digits: number) => n.toFixed(digits).replace(".", ",");
  return b >= 1e9 ? `${fr(b / 1e9, 2)} Go` : b >= 1e6 ? `${fr(b / 1e6, 1)} Mo` : `${Math.max(1, Math.round(b / 1e3))} Ko`;
}

export function formatDuration(totalSecs: number): string {
  const h = Math.floor(totalSecs / 3600);
  const m = Math.round((totalSecs % 3600) / 60);
  return h > 0 ? `${h} h ${m} min` : `${m} min`;
}

const rtf = new Intl.RelativeTimeFormat("fr", { numeric: "auto" });

/** "il y a 3 heures", "hier"... for a past Unix time in seconds. */
export function timeAgo(unixSecs: number, nowSecs = Date.now() / 1000): string {
  const ago = Math.max(0, nowSecs - unixSecs);
  if (ago < 60) return "à l'instant";
  if (ago < 3600) return rtf.format(-Math.floor(ago / 60), "minute");
  if (ago < 86400) return rtf.format(-Math.floor(ago / 3600), "hour");
  return rtf.format(-Math.floor(ago / 86400), "day");
}

const LOSSLESS = ["FLAC", "ALAC", "PCM/WAV", "PCM/AIFF", "WavPack", "APE"];

/** Quality as read from the file's stream headers. "Hi-Res" only for lossless above CD quality. */
export function quality(t: { codec: string | null; sampleRate: number | null; bitDepth: number | null; bitrate: number | null; channels?: number | null }) {
  const codec = t.codec ?? "?";
  const lossless = LOSSLESS.includes(codec);
  const hiRes = lossless && ((t.sampleRate ?? 0) > 48000 || (t.bitDepth ?? 0) > 16);
  const detail = lossless
    ? [t.bitDepth && `${t.bitDepth} bits`, t.sampleRate && `${(t.sampleRate / 1000).toLocaleString("fr-FR")} kHz`].filter(Boolean).join(" / ")
    : t.bitrate ? `${t.bitrate} kbps` : "";
  const ch = t.channels ?? 2;
  const surround = ch === 6 ? "5.1" : ch === 8 ? "7.1" : ch > 2 ? `${ch} canaux` : "";
  return { codec, lossless, hiRes, detail, surround };
}
