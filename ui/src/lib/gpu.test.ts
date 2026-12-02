import { describe, expect, it } from "vitest";
import { isIntegratedGpu } from "./gpu";

// Names as WebView2 reports them through ANGLE on Windows.
const angle = (vendor: string, name: string) => `ANGLE (${vendor}, ${name} (0x00001638) Direct3D11 vs_5_0 ps_5_0, D3D11)`;

describe("isIntegratedGpu", () => {
  it("knows the graphics built into Intel processors", () => {
    expect(isIntegratedGpu(angle("Intel", "Intel(R) UHD Graphics 620"))).toBe(true);
    expect(isIntegratedGpu(angle("Intel", "Intel(R) Iris(R) Xe Graphics"))).toBe(true);
  });

  it("knows the graphics built into AMD processors", () => {
    for (const name of [
      "AMD Radeon(TM) Graphics",
      "AMD Radeon Graphics",
      "AMD Radeon(TM) Vega 8 Graphics",
      "AMD Radeon(TM) RX Vega 11 Graphics",
      "AMD Radeon(TM) 680M",
      "AMD Radeon(TM) 780M Graphics",
      "AMD Radeon(TM) R7 Graphics",
      "AMD Radeon HD 8650G",
    ]) {
      expect(isIntegratedGpu(angle("AMD", name)), name).toBe(true);
    }
  });

  it("leaves dedicated cards alone", () => {
    for (const [vendor, name] of [
      ["AMD", "AMD Radeon RX 6600 XT"],
      ["AMD", "Radeon RX 580 Series"],
      ["AMD", "AMD Radeon RX Vega 56"],
      ["AMD", "AMD Radeon (TM) R9 380 Series"],
      ["AMD", "AMD Radeon RX 7600M XT"],
      ["NVIDIA", "NVIDIA GeForce RTX 3060"],
    ]) {
      expect(isIntegratedGpu(angle(vendor, name)), name).toBe(false);
    }
  });

  it("treats an unknown or software renderer as a weak one", () => {
    expect(isIntegratedGpu("")).toBe(true);
    expect(isIntegratedGpu(angle("Microsoft", "Microsoft Basic Render Driver"))).toBe(true);
  });
});
