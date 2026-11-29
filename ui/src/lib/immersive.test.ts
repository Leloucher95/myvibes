import { describe, expect, it } from "vitest";
import { clampLayout, parseLayout, availableWidth, DEFAULT_LAYOUT, type ZoneLayout } from "./immersive.svelte";

const center = (l: ZoneLayout, total: number) => total - (l.left.visible ? l.left.width : 0) - (l.right.visible ? l.right.width : 0);

describe("clampLayout", () => {
  it("keeps the default layout on a large screen", () => {
    expect(clampLayout(DEFAULT_LAYOUT, 1600)).toEqual(DEFAULT_LAYOUT);
  });

  it("never squeezes the centre under 360 px", () => {
    const wide = { left: { visible: true, width: 560 }, right: { visible: true, width: 560 } };
    const l = clampLayout(wide, 1280);
    expect(center(l, 1280)).toBeGreaterThanOrEqual(360);
    expect(l.left.visible && l.right.visible).toBe(true);
  });

  it("shrinks both sides before hiding any", () => {
    const l = clampLayout(DEFAULT_LAYOUT, 900);
    expect(center(l, 900)).toBeGreaterThanOrEqual(360);
    expect(l.left.visible && l.right.visible).toBe(true);
  });

  it("hides the library first when both sides cannot fit", () => {
    const l = clampLayout(DEFAULT_LAYOUT, 700);
    expect(center(l, 700)).toBeGreaterThanOrEqual(360);
    expect(l.left.visible).toBe(false);
    expect(l.right.visible).toBe(true);
  });

  it("keeps each side between 220 and 560 px", () => {
    const l = clampLayout({ left: { visible: true, width: 100 }, right: { visible: true, width: 900 } }, 2000);
    expect(l.left.width).toBe(220);
    expect(l.right.width).toBe(560);
  });
});

describe("parseLayout", () => {
  it("falls back to the default on bad data", () => {
    expect(parseLayout("x")).toEqual(DEFAULT_LAYOUT);
    expect(parseLayout(null)).toEqual(DEFAULT_LAYOUT);
    expect(parseLayout('{"left":{"visible":false,"width":300},"right":{"visible":true,"width":400}}').left).toEqual({ visible: false, width: 300 });
  });
});

describe("availableWidth", () => {
  it("leaves out the two splitters and, before first render, the page padding", () => {
    expect(availableWidth(1024, 1000)).toBe(976);
    expect(availableWidth(1024, null)).toBe(976);
  });
});
