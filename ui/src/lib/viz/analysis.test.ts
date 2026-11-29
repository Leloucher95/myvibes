import { describe, expect, it } from "vitest";
import { createHub, sanitizeFrame } from "./analysis";

describe("analysis hub", () => {
  it("asks the engine once, however many visualizers listen", () => {
    const calls: string[] = [];
    const hub = createHub(() => calls.push("start"), () => calls.push("stop"));
    const a = hub.add(() => {});
    const b = hub.add(() => {});
    expect(calls).toEqual(["start"]);
    a();
    expect(calls).toEqual(["start"]); // the other one still needs frames
    b();
    expect(calls).toEqual(["start", "stop"]);
    hub.add(() => {});
    expect(calls).toEqual(["start", "stop", "start"]);
  });

  it("removing the same listener twice does not stop the others", () => {
    const calls: string[] = [];
    const hub = createHub(() => calls.push("start"), () => calls.push("stop"));
    const a = hub.add(() => {});
    hub.add(() => {});
    a();
    a();
    expect(calls).toEqual(["start"]);
  });

  it("does not stop the engine when a new visualizer replaces the last one", () => {
    // Going from one screen to another unmounts a visualizer and mounts the next in the same tick.
    const calls: string[] = [];
    let flush = () => {};
    const hub = createHub(() => calls.push("start"), () => calls.push("stop"), (f) => (flush = f));
    const a = hub.add(() => {});
    a();
    const b = hub.add(() => {});
    flush();
    expect(calls).toEqual(["start"]);
    b();
    flush();
    expect(calls).toEqual(["start", "stop"]);
  });

  it("hands sanitized frames to every listener, null when nothing plays", () => {
    const hub = createHub(() => {}, () => {});
    const seen: unknown[] = [];
    hub.add((f) => seen.push(f?.bands ?? null));
    hub.push({ bands: [0.5], wave: [0], level: 0.2, peak: 0.3, bass: 0, mid: 0, treble: 0 });
    hub.push(null);
    hub.push("garbage");
    expect(seen).toEqual([[0.5], null, null]);
  });
});

describe("sanitizeFrame", () => {
  it("clamps and replaces what is not a finite number", () => {
    const f = sanitizeFrame({ bands: [0.5, NaN, 2], wave: [-3, 0.2], level: Infinity });
    expect(f).toEqual({ bands: [0.5, 0, 1], wave: [-1, 0.2], level: 0, peak: 0, bass: 0, mid: 0, treble: 0 });
  });

  it("rejects what is not a frame", () => {
    for (const v of [[], null, undefined, 3, { bands: [] }, { bands: [1] }, { bands: "x", wave: [0] }]) expect(sanitizeFrame(v)).toBeNull();
  });
});
