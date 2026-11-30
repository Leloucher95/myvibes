import { describe, expect, it } from "vitest";
import { CATEGORIES, creditLine, inCategory, licenseLabel, posterOf, sizeLine } from "./sceneLib";

describe("scene library", () => {
  it("has the seventeen categories, each with search words", () => {
    expect(CATEGORIES).toHaveLength(17);
    expect(new Set(CATEGORIES.map((c) => c.id)).size).toBe(17);
    for (const c of CATEGORIES) {
      expect(c.label.length).toBeGreaterThan(2);
      expect(c.query).toMatch(/^[a-z ]+$/);
    }
  });

  it("writes a credit line", () => {
    const c = { source: "Wikimedia Commons", author: "BLM Oregon & Washington", license: "Public domain", licenseUrl: "", pageUrl: "" };
    expect(creditLine(c)).toBe("Wikimedia Commons · BLM Oregon & Washington · Domaine public");
    expect(creditLine({ ...c, author: "" })).toBe("Wikimedia Commons · Domaine public");
    expect(creditLine(null)).toBe("");
    expect(licenseLabel("CC BY 3.0")).toBe("CC BY 3.0");
  });

  it("describes a file with what is known only", () => {
    expect(sizeLine({ height: 1080, duration: 12, size: 15_632_597 })).toBe("1080p · 12 s · 15,6 Mo");
    expect(sizeLine({ height: 0, duration: 0, size: 0 })).toBe("");
    expect(sizeLine({ height: 720, duration: 0, size: 3_562_083 })).toBe("720p · 3,6 Mo");
  });

  it("filters by category and finds the bundled poster", () => {
    const list = [{ id: "commons:a", category: "forets" }, { id: "commons:b", category: "ciels" }, { id: "pixabay:1", category: null }];
    expect(inCategory(list, "forets").map((s) => s.id)).toEqual(["commons:a"]);
    expect(inCategory(list, null)).toHaveLength(3);
    expect(posterOf({ id: "commons:foret-lac", posterUrl: "https://thumb.wikimedia.org/x.jpg" })).toBe("/scenes/foret-lac.jpg");
    expect(posterOf({ id: "pixabay:125", posterUrl: "https://cdn.pixabay.com/t.jpg" })).toBe("https://cdn.pixabay.com/t.jpg");
    expect(posterOf({ id: "pixabay:125", posterUrl: "" })).toBeNull();
  });
});
