import { describe, expect, it } from "vitest";
import { FREQS, bandName, bandNote, fmtDb } from "./eq";

describe("equalizer texts", () => {
  it("describes every band that really exists", () => {
    for (const f of [...FREQS["10"], ...FREQS["5"]]) expect(bandNote(f).length).toBeGreaterThan(10);
  });

  it("uses the nearest described band", () => {
    expect(bandNote(60)).toBe(bandNote(62));
    expect(bandNote(12000)).toBe(bandNote(16000));
    expect(bandNote(250)).toContain("chaleur");
  });

  it("names frequencies and gains with their unit", () => {
    expect(bandName(62)).toBe("62 Hz");
    expect(bandName(1000)).toBe("1 kHz");
    expect(fmtDb(3)).toBe("+3,0 dB");
    expect(fmtDb(0)).toBe("0,0 dB");
    expect(fmtDb(-2.5)).toBe("−2,5 dB");
  });
});
