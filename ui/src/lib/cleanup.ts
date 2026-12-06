// Library clean-up: what Rust found (`library::cleanup`), and what the screen may send back.
// Nothing here proposes a title or picks a file: Rust reads the tags, the user chooses.

import type { Track } from "./library.svelte";

/** Mirror of `cleanup::Fix`: what the file's own tags say. */
export interface Fix { title: string; artist: string; album: string }
/** A track whose title says nothing; `proposal` is null when its tags are missing or doubtful. */
export interface TitleRow { track: Track; proposal: Fix | null }
export interface Titles { rows: TitleRow[]; undoable: number }
/** `copy`: files of a group with the same number are the same bytes; null = no other file like it. */
export interface DupTrack { track: Track; size: number; copy: number | null }
export interface DupGroup { tracks: DupTrack[] }
export interface TrashReport { trashed: number; errors: string[] }

/**
 * What « Appliquer » sends: a checked proposal goes without its text (Rust reads the tags again),
 * a row without proposal goes only with the title the user typed.
 */
export function titleRequests(rows: TitleRow[], checked: Set<number>, typed: Record<number, string>): { id: number; title: string | null }[] {
  return rows.flatMap((r): { id: number; title: string | null }[] => {
    if (r.proposal) return checked.has(r.track.id) ? [{ id: r.track.id, title: null }] : [];
    const title = typed[r.track.id]?.trim();
    return title ? [{ id: r.track.id, title }] : [];
  });
}

export const copyLabel = (t: DupTrack) => (t.copy === null ? "Version différente" : "Copie identique");

export function groupLabel(g: DupGroup): string {
  const sets = new Set(g.tracks.map((t) => t.copy));
  if (sets.size === 1) return sets.has(null) ? "Versions différentes" : "Copies identiques";
  return [...sets].every((s) => s === null) ? "Versions différentes" : "Copies identiques et versions différentes";
}

/** Whether the box of `id` may change: checking it must leave at least one file of its group. */
export function canCheck(g: DupGroup, selected: Set<number>, id: number): boolean {
  if (selected.has(id)) return true;
  return g.tracks.some((t) => t.track.id !== id && !selected.has(t.track.id));
}

export function trashMessage(r: TrashReport): string {
  const done = r.trashed ? `${r.trashed} fichier(s) envoyé(s) à la corbeille Windows.` : "Aucun fichier supprimé.";
  return r.errors.length ? `${done} ${r.errors.length} non supprimé(s) : ${r.errors.join(" ; ")}` : done;
}
