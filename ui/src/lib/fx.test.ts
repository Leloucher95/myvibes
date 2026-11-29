import { describe, expect, it } from "vitest";
import { effectiveFx, DEFAULT_FX } from "./fx";

describe("effectiveFx", () => {
  it("gives every effect at 60 fps in immersive mode", () => {
    expect(effectiveFx("immersif", 0, DEFAULT_FX)).toEqual({ video: true, animate: true, blur: true, fps: 60 });
  });

  it("caps the balanced profile at 30 fps", () => {
    expect(effectiveFx("equilibre", 0, DEFAULT_FX).fps).toBe(30);
  });

  it("turns everything off in eco mode, whatever the toggles say", () => {
    expect(effectiveFx("eco", 0, DEFAULT_FX)).toEqual({ video: false, animate: false, blur: false, fps: 30 });
  });

  it("lets the user switch the video off on its own", () => {
    expect(effectiveFx("immersif", 0, { video: false, animations: true, blur: true }).video).toBe(false);
  });

  it("applies the automatic reduction steps in order", () => {
    expect(effectiveFx("immersif", 1, DEFAULT_FX)).toEqual({ video: true, animate: true, blur: true, fps: 30 });
    expect(effectiveFx("immersif", 2, DEFAULT_FX).video).toBe(false);
    expect(effectiveFx("immersif", 3, DEFAULT_FX).blur).toBe(false);
    expect(effectiveFx("immersif", 4, DEFAULT_FX).animate).toBe(false);
  });
});
