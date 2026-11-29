import { describe, expect, it } from "vitest";
import { formatTime } from "./format";

describe("formatTime", () => {
  it("formats minutes and hours", () => {
    expect(formatTime(0)).toBe("0:00");
    expect(formatTime(61.9)).toBe("1:01");
    expect(formatTime(3725)).toBe("1:02:05");
    expect(formatTime(NaN)).toBe("0:00");
  });
});

import { quality } from "./format";

describe("quality", () => {
  it("only calls lossless above CD quality Hi-Res", () => {
    expect(quality({ codec: "FLAC", sampleRate: 96000, bitDepth: 24, bitrate: null }).hiRes).toBe(true);
    expect(quality({ codec: "FLAC", sampleRate: 44100, bitDepth: 16, bitrate: null }).hiRes).toBe(false);
    expect(quality({ codec: "Opus", sampleRate: 48000, bitDepth: null, bitrate: 160 }).hiRes).toBe(false);
    expect(quality({ codec: "AAC", sampleRate: 96000, bitDepth: null, bitrate: 256 }).hiRes).toBe(false);
  });
});
