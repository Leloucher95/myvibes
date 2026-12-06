import { describe, expect, it } from "vitest";
import { canCheck, copyLabel, groupLabel, titleRequests, trashMessage, type DupGroup, type TitleRow } from "./cleanup";
import type { Track } from "./library.svelte";

const track = (id: number, title = "AUD") => ({ id, title, artist: "a", album: "b", path: `C:\m\${id}.flac` }) as Track;
const dup = (id: number, copy: number | null) => ({ track: track(id, "T"), size: 10, copy });
const group = (...tracks: ReturnType<typeof dup>[]): DupGroup => ({ tracks });

describe("generic titles", () => {
  const rows: TitleRow[] = [
    { track: track(1), proposal: { title: "Get Lucky", artist: "Daft Punk", album: "RAM" } },
    { track: track(2), proposal: { title: "Autre", artist: "a", album: "b" } },
    { track: track(3), proposal: null },
    { track: track(4), proposal: null },
  ];

  it("sends a proposal only when its row is checked, and never its text", () => {
    expect(titleRequests(rows, new Set([1]), {})).toEqual([{ id: 1, title: null }]);
    expect(titleRequests(rows, new Set(), {})).toEqual([]);
  });

  it("sends a typed title only where the file proposes nothing, and only when something was typed", () => {
    expect(titleRequests(rows, new Set(), { 3: "  Ma démo ", 4: "   " })).toEqual([{ id: 3, title: "Ma démo" }]);
    // Checking a row without a proposal invents nothing.
    expect(titleRequests(rows, new Set([4]), {})).toEqual([]);
    // A title typed on a row that has a proposal does not replace the checkbox.
    expect(titleRequests(rows, new Set(), { 1: "x" })).toEqual([]);
  });
});

describe("duplicates", () => {
  it("says which files are the same bytes and which are other versions", () => {
    expect(copyLabel(dup(1, 0))).toBe("Copie identique");
    expect(copyLabel(dup(1, null))).toBe("Version différente");
    expect(groupLabel(group(dup(1, 0), dup(2, 0)))).toBe("Copies identiques");
    expect(groupLabel(group(dup(1, null), dup(2, null)))).toBe("Versions différentes");
    expect(groupLabel(group(dup(1, 0), dup(2, 0), dup(3, null)))).toBe("Copies identiques et versions différentes");
    // Two pairs of copies are still different versions of one another.
    expect(groupLabel(group(dup(1, 0), dup(2, 0), dup(3, 1), dup(4, 1)))).toBe("Copies identiques et versions différentes");
  });

  it("always leaves one file of a group", () => {
    const g = group(dup(1, 0), dup(2, 0), dup(3, null));
    expect(canCheck(g, new Set(), 1)).toBe(true);
    expect(canCheck(g, new Set([1]), 2)).toBe(true);
    expect(canCheck(g, new Set([1, 2]), 3)).toBe(false);
    // Unchecking is always possible; files of other groups do not count.
    expect(canCheck(g, new Set([1, 2]), 2)).toBe(true);
    expect(canCheck(g, new Set([1, 8, 9]), 2)).toBe(true);
  });

  it("reports what went to the recycle bin and what did not", () => {
    expect(trashMessage({ trashed: 2, errors: [] })).toBe("2 fichier(s) envoyé(s) à la corbeille Windows.");
    expect(trashMessage({ trashed: 1, errors: ["a.flac : utilisé"] })).toBe("1 fichier(s) envoyé(s) à la corbeille Windows. 1 non supprimé(s) : a.flac : utilisé");
    expect(trashMessage({ trashed: 0, errors: ["a", "b"] })).toBe("Aucun fichier supprimé. 2 non supprimé(s) : a ; b");
  });
});
