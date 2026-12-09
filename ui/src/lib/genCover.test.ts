import { describe, expect, it } from "vitest";
import { coverArt, coverSeed, genCover, type GenKind } from "./genCover";

const KINDS: GenKind[] = ["arcs", "horizon", "moon", "word", "band", "aurora", "sun", "fog", "rings", "tide", "dune"];
const seeds = Array.from({ length: 2000 }, (_, i) => `seed-${i}`);

describe("generated covers", () => {
  it("same seed, same cover", () => {
    expect(genCover("atelier nord|maree basse", "Les heures lentes")).toEqual(genCover("atelier nord|maree basse", "Les heures lentes"));
  });

  it("an album shares one cover", () => {
    const a = coverSeed({ title: "Les heures lentes", artist: "Atelier Nord", album: "Marée basse" });
    const b = coverSeed({ title: "Orage doux", artist: "atelier nord", album: "MAREE BASSE" });
    expect(a).toBe(b);
  });

  it("every track of an album draws the same cover as its card, whoever sings", () => {
    const draw = (t: { title: string; artist: string; album: string }) => {
      const { seed, title } = coverArt(t);
      return genCover(seed!, title!);
    };
    // 300 albums: about one in eleven lands on the word, drawn from the album's name.
    for (let i = 0; i < 300; i++) {
      const album = `Album ${i} des marées`;
      const card = draw({ title: "", artist: "Atelier Nord", album });
      for (const t of [
        { title: "Les heures lentes", artist: "Atelier Nord", album },
        { title: "Orage doux", artist: "Atelier Nord feat. Lina Sorel", album },
        { title: "Supercalifragilistique", artist: "Saule & Fer", album },
      ]) expect(draw(t), `${album} / ${t.title}`).toEqual(card);
    }
    expect(coverArt(null)).toEqual({});
  });

  it("unknown albums do not all look alike", () => {
    for (const album of ["Album inconnu", "", "  "]) {
      const a = coverSeed({ title: "Nuit claire", artist: "Artiste inconnu", album });
      const b = coverSeed({ title: "Ligne 9", artist: "Artiste inconnu", album });
      expect(a, album).not.toBe(b);
    }
  });

  it("every composition shows up", () => {
    const seen = new Set(seeds.map((s) => genCover(s, "Les heures lentes").kind));
    expect([...seen].sort()).toEqual([...KINDS].sort());
  });

  it("the word is short and never empty", () => {
    for (const title of ["Sel", "   ", "123 — !!!", "🎵🎵", "東京の夜", "Supercalifragilistique", "L'été", "Élan"]) {
      for (const s of seeds) {
        const c = genCover(s, title);
        if (c.kind === "word") {
          expect(c.word.length, title).toBeGreaterThan(1);
          expect(c.word.length, title).toBeLessThanOrEqual(6);
        } else expect(c.word, title).toBe("");
      }
    }
    // No letters, or none drawn at the width of a Latin letter: never a word, the rings instead.
    for (const title of ["123 — !!!", "🎵🎵", "   ", "東京の夜"]) expect(seeds.some((s) => genCover(s, title).kind === "word"), title).toBe(false);
    const word = (title: string) => seeds.map((s) => genCover(s, title)).find((c) => c.kind === "word")?.word;
    expect(word("Sel")).toBe("sel");
    expect(word("L'été")).toBe("été");
    expect(word("Élan")).toBe("élan");
  });

  it("two different colours", () => {
    for (const s of seeds) {
      const { a, b } = genCover(s, "x");
      expect(a).not.toBe(b);
      for (const v of [a, b]) expect(v >= 1 && v <= 6 && Number.isInteger(v), s).toBe(true);
    }
  });
});
