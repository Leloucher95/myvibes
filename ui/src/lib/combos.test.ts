import { describe, expect, it } from "vitest";
import { parseCombos } from "./combos.svelte";

const combo = (name: string, themeId = "verre") => ({ name, themeId, scene: { kind: "theme" } });

describe("parseCombos", () => {
  it("returns nothing for missing or broken data", () => {
    expect(parseCombos(null)).toEqual([]);
    expect(parseCombos("not json")).toEqual([]);
    expect(parseCombos('{"a":1}')).toEqual([]);
  });

  it("keeps the last preset of a given name", () => {
    const out = parseCombos(JSON.stringify([combo("Soir", "amoled"), combo("Soir", "nature")]));
    expect(out).toHaveLength(1);
    expect(out[0].themeId).toBe("nature");
  });

  it("drops entries without a name or a theme", () => {
    expect(parseCombos(JSON.stringify([{ name: "", themeId: "a", scene: { kind: "theme" } }, { name: "X", scene: { kind: "theme" } }, combo("Ok")]))).toEqual([combo("Ok")]);
  });

  it("keeps at most 50 presets", () => {
    expect(parseCombos(JSON.stringify(Array.from({ length: 60 }, (_, i) => combo(`P${i}`))))).toHaveLength(50);
  });
});
