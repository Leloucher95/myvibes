import { describe, expect, it } from "vitest";
import { enrichProgress, formatLufs, loudnessProgress } from "./loudness";

describe("formatLufs", () => {
  it("writes a measure the French way", () => {
    expect(formatLufs(-9.64)).toBe("−9,6 LUFS");
    expect(formatLufs(-18)).toBe("−18,0 LUFS");
    expect(formatLufs(0.4)).toBe("0,4 LUFS");
  });
});

describe("loudnessProgress", () => {
  const s = { enabled: true, running: false, measured: 0, pending: 0, unmeasurable: 0 };

  it("says how far the measuring is", () => {
    expect(loudnessProgress({ ...s, running: true, measured: 120, pending: 380 })).toBe("120 titre(s) mesuré(s) sur 500 — mesure en cours, 380 restant(s).");
    expect(loudnessProgress({ ...s, measured: 120, pending: 380 })).toBe("120 titre(s) mesuré(s) sur 500 — 380 en attente.");
    expect(loudnessProgress({ ...s, measured: 500 })).toBe("500 titre(s) mesuré(s) sur 500.");
  });

  it("says which tracks play untouched, and why", () => {
    expect(loudnessProgress({ ...s, measured: 498, unmeasurable: 2 })).toBe("498 titre(s) mesuré(s) sur 500. 2 titre(s) illisible(s) ou silencieux restent lus tels quels.");
  });

  it("has nothing to count in an empty library", () => {
    expect(loudnessProgress(s)).toBe("Aucun titre dans la bibliothèque.");
  });
});

describe("enrichProgress", () => {
  const s = { enabled: true, running: false, pending: 0, lookedUp: 0, completed: 0 };

  it("tells what was looked up from what was found", () => {
    expect(enrichProgress({ ...s, running: true, pending: 40, lookedUp: 10, completed: 6 })).toBe("6 titre(s) complété(s) sur 10 recherché(s) — recherche en cours, 40 restant(s).");
    expect(enrichProgress({ ...s, pending: 40, lookedUp: 10, completed: 6 })).toBe("6 titre(s) complété(s) sur 10 recherché(s) — 40 en attente.");
    expect(enrichProgress({ ...s, lookedUp: 50, completed: 31 })).toBe("31 titre(s) complété(s) sur 50 recherché(s).");
  });

  it("says when there is nothing to complete", () => {
    expect(enrichProgress(s)).toBe("Aucun titre incomplet à rechercher.");
  });
});
