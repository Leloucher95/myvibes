import { describe, expect, it } from "vitest";
import { metaText, reasonText, stepText, type Report } from "./lyricsReport";

const report = (p: Partial<Report>): Report => ({ steps: [], artist: "Daft Punk", title: "Get Lucky", album: "", duration: 248, corrected: false, provider: "LRCLIB", providerNote: "", reason: null, retryAfter: null, error: null, cached: false, ...p });

describe("stepText", () => {
  it("says what a local file step found", () => {
    expect(stepText({ source: "lrc", query: "piste.lrc", results: 0 }, "LRCLIB")).toBe("Fichier .lrc du même nom (piste.lrc) : absent");
    expect(stepText({ source: "tags", query: "", results: 1 }, "LRCLIB")).toBe("Paroles dans les tags du fichier : trouvé");
  });
  it("counts the results of an online step, with its query", () => {
    expect(stepText({ source: "searchTitle", query: "Get Lucky", results: 0 }, "LRCLIB")).toBe("LRCLIB : recherche par titre (Get Lucky) : aucun résultat");
    expect(stepText({ source: "exact", query: "a · b", results: 1 }, "LRCLIB")).toBe("LRCLIB : correspondance exacte (a · b) : 1 résultat");
    expect(stepText({ source: "searchWords", query: "x", results: 12 }, "LRCLIB")).toBe("LRCLIB : recherche par mots-clés (x) : 12 résultats");
  });
});

describe("reasonText", () => {
  it("explains every reason in French", () => {
    for (const reason of ["noTitle", "unknownArtist", "notFound", "poorMatch", "durationMismatch", "versionMismatch", "network", "rateLimited", "onlineDisabled", "instrumental", "rejected"] as const) {
      expect(reasonText(report({ reason }))).not.toBe("Aucune parole trouvée.");
    }
    expect(reasonText(report({}))).toBe("Aucune parole trouvée.");
  });
  it("gives the wait asked by the provider and the network error", () => {
    expect(reasonText(report({ reason: "rateLimited", retryAfter: 120 }))).toBe("LRCLIB demande d'attendre 120 s avant une nouvelle recherche.");
    expect(reasonText(report({ reason: "network", error: "LRCLIB a répondu 503" }))).toBe("LRCLIB n'a pas pu être joint (LRCLIB a répondu 503).");
  });
});

describe("metaText", () => {
  it("lists the metadata used, unknown ones named", () => {
    expect(metaText(report({ album: "Random Access Memories" }))).toBe("Artiste : Daft Punk · Titre : Get Lucky · Album : Random Access Memories · Durée : 4:08");
    expect(metaText(report({ artist: "", duration: 0 }))).toBe("Artiste : inconnu · Titre : Get Lucky");
  });
});
