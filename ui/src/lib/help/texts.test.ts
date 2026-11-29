import { describe, expect, it } from "vitest";
import { HELP, LEVELS } from "./texts";

describe("help texts", () => {
  it("offers three levels", () => {
    expect(LEVELS.map((l) => l.id)).toEqual(["beginner", "intermediate", "advanced"]);
  });

  for (const [id, t] of Object.entries(HELP)) {
    it(`${id}: is complete`, () => {
      expect(t.title.trim()).not.toBe("");
      expect(t.short.length).toBeGreaterThan(20);
      expect(t.short.length).toBeLessThanOrEqual(160);
      const levels = [t.beginner, t.intermediate, t.advanced];
      for (const text of levels) expect(text.length).toBeGreaterThanOrEqual(60);
      expect(new Set(levels).size).toBe(3);
    });

    it(`${id}: announces no unmeasured figure`, () => {
      for (const text of [t.short, t.beginner, t.intermediate, t.advanced]) {
        expect(text).not.toMatch(/\d\s*% (de |du )?(CPU|processeur)/i);
        expect(text).not.toMatch(/\d\s*(ips|fps|images\/s gagn)/i);
        expect(text).not.toMatch(/\d\s*(Mo|Go) de (mémoire|RAM)/i);
      }
    });
  }
});
