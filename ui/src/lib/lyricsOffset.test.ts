import { describe, expect, it } from "vitest";
import { activeLine, offsetKey } from "./lyricsOffset";

describe("activeLine", () => {
  const times = [0, 4, 8];
  it("lights the line being sung, slightly early", () => {
    expect(activeLine(times, 4.0, 0)).toBe(1);
    expect(activeLine(times, 3.9, 0)).toBe(1);
    expect(activeLine(times, 3.5, 0)).toBe(0);
  });
  it("shows lyrics later with a positive offset", () => {
    expect(activeLine(times, 4.0, 1)).toBe(0);
  });
  it("is -1 before the first line", () => {
    expect(activeLine(times, -1, 0)).toBe(-1);
  });
});

describe("offsetKey", () => {
  it("is per track, case-insensitive", () => {
    expect(offsetKey("Kiro", "Néons")).toBe("lyrics.offset.kiro|néons");
  });
});
