import { describe, expect, it } from "vitest";
import type { Job } from "./downloads.svelte";
import { progressLine, queueSummary } from "./dlText";
import { formatBytes } from "./format";

const job = (p: Partial<Job>): Job => ({ id: 1, input: "x", mode: "immersion", status: "downloading", priority: 0, title: null, artist: null, source: null, format: null, path: null, error: null, note: null, progress: 0, speed: 0, eta: 0, size: 0, createdAt: 0, finishedAt: null, ...p });

describe("formatBytes", () => {
  it("formats sizes and stays silent when unknown", () => {
    expect(formatBytes(0)).toBe("");
    expect(formatBytes(NaN)).toBe("");
    expect(formatBytes(-5)).toBe("");
    expect(formatBytes(1500)).toBe("2 Ko");
    expect(formatBytes(12_400_000)).toBe("12,4 Mo");
    expect(formatBytes(2_500_000_000)).toBe("2,50 Go");
  });
});

describe("queueSummary", () => {
  it("counts what runs, waits and is paused", () => {
    const jobs = [{ status: "downloading" }, { status: "analyzing" }, { status: "queued" }, { status: "queued" }, { status: "queued" }, { status: "paused" }, { status: "done" }] as Pick<Job, "status">[];
    expect(queueSummary(jobs, 3)).toBe("2 en cours · 3 en attente · 1 en pause — jusqu'à 3 à la fois");
  });
  it("omits empty counts", () => {
    expect(queueSummary([{ status: "queued" }], 1)).toBe("1 en attente — 1 à la fois");
    expect(queueSummary([{ status: "done" }], 2)).toBe("Rien en cours.");
    expect(queueSummary([], 2)).toBe("Rien en cours.");
  });
});

describe("progressLine", () => {
  it("invents nothing when yt-dlp gave no size, speed or time", () => {
    expect(progressLine(job({}))).toBe("Téléchargement");
    expect(progressLine(job({ eta: NaN, speed: NaN, size: NaN }))).toBe("Téléchargement");
  });
  it("shows downloaded and total size when the total is known", () => {
    expect(progressLine(job({ size: 31_000_000, progress: 40, format: "FLAC 16/44.1" }))).toBe("Téléchargement · FLAC 16/44.1 · 12,4 Mo sur 31,0 Mo");
  });
  it("shows speed and remaining time only together", () => {
    expect(progressLine(job({ size: 31_000_000, progress: 40, speed: 2_000_000, eta: 75 }))).toBe("Téléchargement · 12,4 Mo sur 31,0 Mo · 2,0 Mo/s · reste 1:15");
    expect(progressLine(job({ status: "queued", size: 31_000_000, speed: 5 }))).toBe("En attente");
  });
  it("shows a known speed even when the total size is not known", () => {
    // Otherwise a live download with no announced size looks stalled.
    expect(progressLine(job({ speed: 2_000_000 }))).toBe("Téléchargement · 2,0 Mo/s");
    expect(progressLine(job({ speed: 2_000_000, eta: 75 }))).toBe("Téléchargement · 2,0 Mo/s · reste 1:15");
    expect(progressLine(job({ speed: 0, eta: 75 }))).toBe("Téléchargement");
  });
});
