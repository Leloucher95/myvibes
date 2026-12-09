import { describe, expect, it } from "vitest";
import { sideRows } from "./sideLibrary";
import type { Group, Playlist } from "./library.svelte";

const group = (name: string, tracks: number): Group => ({ name, tracks, albums: 1, cover: null });
const playlist = (id: number, name: string, tracks: number, smart = false): Playlist => ({ id, name, smart: smart ? { match: "all", rules: [], sort: "added", limit: null } : null, tracks, duration: 0, cover: null });
const data = {
  playlists: [playlist(1, "Soirée", 12), playlist(2, "Hi-Res récents", 0, true)],
  artists: [group("Amaya", 1), group("Kiro", 30), group("Nova Lane", 8)],
  genres: [group("Jazz", 46), group("Pop", 3)],
};

describe("library of the Ondify side bar", () => {
  it("shows the playlists first, then the largest artists and genres, a dozen at most", () => {
    const rows = sideRows("all", data);
    expect(rows.map((r) => r.label)).toEqual(["Soirée", "Hi-Res récents", "Jazz", "Kiro", "Nova Lane", "Pop", "Amaya"]);
    const many = { playlists: [], artists: Array.from({ length: 40 }, (_, i) => group(`A${i}`, i)), genres: [] };
    expect(sideRows("all", many)).toHaveLength(12);
    expect(sideRows("all", many)[0].label).toBe("A39");
  });

  it("lists every row of one kind, in the library's order", () => {
    expect(sideRows("artists", data).map((r) => r.label)).toEqual(["Amaya", "Kiro", "Nova Lane"]);
    expect(sideRows("genres", data).map((r) => r.label)).toEqual(["Jazz", "Pop"]);
    expect(sideRows("playlists", data).map((r) => r.label)).toEqual(["Soirée", "Hi-Res récents"]);
  });

  it("says what each row is, artists with a round picture", () => {
    const [soiree, smart] = sideRows("playlists", data);
    expect(soiree).toMatchObject({ kind: "playlist", meta: "Playlist · 12 titres", round: false });
    expect(smart.meta).toBe("Playlist intelligente");
    expect(sideRows("artists", data)[0]).toMatchObject({ kind: "artist", meta: "Artiste · 1 titre", round: true });
    expect(sideRows("genres", data)[0]).toMatchObject({ kind: "genre", meta: "Genre · 46 titres", round: false });
  });

  it("is empty for an empty library", () => {
    expect(sideRows("all", { playlists: [], artists: [], genres: [] })).toEqual([]);
  });
});
