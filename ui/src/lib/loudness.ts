// Volume normalisation and online completion: what Rust reports, put into words. Every number
// shown comes from a measure or a count made by Rust; nothing is estimated here.

/** Mirror of `loudness::Status`. */
export interface LoudnessStatus { enabled: boolean; running: boolean; measured: number; pending: number; unmeasurable: number }
/** Mirror of `enrich::Status`. */
export interface EnrichStatus { enabled: boolean; running: boolean; pending: number; lookedUp: number; completed: number }

/** « −9,6 LUFS ». */
export const formatLufs = (lufs: number) => `${lufs < 0 ? "−" : ""}${Math.abs(lufs).toFixed(1).replace(".", ",")} LUFS`;

export function loudnessProgress(s: LoudnessStatus): string {
  const total = s.measured + s.pending + s.unmeasurable;
  if (total === 0) return "Aucun titre dans la bibliothèque.";
  const left = s.pending === 0 ? "" : s.running ? ` — mesure en cours, ${s.pending} restant(s)` : ` — ${s.pending} en attente`;
  const odd = s.unmeasurable > 0 ? ` ${s.unmeasurable} titre(s) illisible(s) ou silencieux restent lus tels quels.` : "";
  return `${s.measured} titre(s) mesuré(s) sur ${total}${left}.${odd}`;
}

export function enrichProgress(s: EnrichStatus): string {
  if (s.lookedUp === 0 && s.pending === 0) return "Aucun titre incomplet à rechercher.";
  const left = s.pending === 0 ? "" : s.running ? ` — recherche en cours, ${s.pending} restant(s)` : ` — ${s.pending} en attente`;
  return `${s.completed} titre(s) complété(s) sur ${s.lookedUp} recherché(s)${left}.`;
}
