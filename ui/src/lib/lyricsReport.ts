// What `lyrics_get` returns (src-tauri/src/lyrics.rs) and the French words of its report.
import { formatTime } from "./format";

export interface Lyrics { synced: [number, string][]; plain: string | null; source: string; confidence: number | null; lrclibId: number | null; instrumental: boolean }
export interface Candidate { id: number; trackName: string; artistName: string; albumName: string; duration: number; synced: boolean; score: number }

export type Source = "imported" | "lrc" | "namedLrc" | "tags" | "chosen" | "exact" | "searchArtistTitle" | "searchTitle" | "searchWords";
export type Reason =
  | "noTitle" | "unknownArtist" | "notFound" | "poorMatch" | "durationMismatch" | "versionMismatch"
  | "network" | "rateLimited" | "onlineDisabled" | "instrumental" | "rejected";

export interface Step { source: Source; query: string; results: number }
export interface Report {
  steps: Step[];
  artist: string;
  title: string;
  album: string;
  duration: number;
  corrected: boolean;
  provider: string;
  providerNote: string;
  reason: Reason | null;
  retryAfter: number | null;
  error: string | null;
  cached: boolean;
}
export interface LyricsResult { lyrics: Lyrics | null; probable: Candidate | null; report: Report }

const SOURCES: Record<Source, string> = {
  imported: "Fichier importé",
  lrc: "Fichier .lrc du même nom",
  namedLrc: "Fichier « Artiste - Titre.lrc »",
  tags: "Paroles dans les tags du fichier",
  chosen: "Paroles choisies par vous",
  exact: "Correspondance exacte",
  searchArtistTitle: "Recherche artiste + titre",
  searchTitle: "Recherche par titre",
  searchWords: "Recherche par mots-clés",
};

/** One line of the report: where, with what, and what came back. */
export function stepText(s: Step, provider: string): string {
  const online = !["imported", "lrc", "namedLrc", "tags"].includes(s.source);
  const where = online ? `${provider} : ${SOURCES[s.source].toLowerCase()}` : SOURCES[s.source];
  const what = s.query ? ` (${s.query})` : "";
  const found = online ? (s.results === 0 ? "aucun résultat" : s.results === 1 ? "1 résultat" : `${s.results} résultats`) : s.results ? "trouvé" : "absent";
  return `${where}${what} : ${found}`;
}

/** The probable reason, in one sentence. */
export function reasonText(r: Report): string {
  switch (r.reason) {
    case "noTitle": return "Le morceau n'a pas de titre exploitable pour une recherche.";
    case "unknownArtist": return "L'artiste est inconnu : la recherche ne peut pas vérifier qu'il s'agit du bon morceau.";
    case "notFound": return `${r.provider} n'a aucune parole pour ce morceau.`;
    case "poorMatch": return `${r.provider} a des résultats, mais aucun ne correspond assez au titre et à l'artiste.`;
    case "durationMismatch": return "Les résultats trouvés n'ont pas la même durée : probablement une autre version du morceau.";
    case "versionMismatch": return "Les résultats trouvés sont une autre version (live, remix, acoustique…).";
    case "network": return `${r.provider} n'a pas pu être joint${r.error ? ` (${r.error})` : ""}.`;
    case "rateLimited": return `${r.provider} demande d'attendre${r.retryAfter ? ` ${r.retryAfter} s` : ""} avant une nouvelle recherche.`;
    case "onlineDisabled": return "La recherche en ligne est désactivée.";
    case "instrumental": return "Morceau instrumental.";
    case "rejected": return "Vous avez indiqué qu'aucun résultat en ligne ne correspond.";
    default: return "Aucune parole trouvée.";
  }
}

/** The metadata the online search used. */
export function metaText(r: Report): string {
  return [
    `Artiste : ${r.artist || "inconnu"}`,
    `Titre : ${r.title || "aucun"}`,
    r.album ? `Album : ${r.album}` : "",
    r.duration > 0 ? `Durée : ${formatTime(r.duration)}` : "",
  ].filter(Boolean).join(" · ");
}
