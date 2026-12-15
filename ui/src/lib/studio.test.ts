import { describe, expect, it } from "vitest";
import { QUALITIES, busy, filming, phaseLabel, type Phase } from "./studio.svelte";

describe("studio", () => {
  it("offers the presets Rust knows", () => {
    expect(QUALITIES.map((q) => q.value)).toEqual(["performance", "balanced", "quality", "native"]);
  });

  it("says each phase in French", () => {
    const phases: Phase[] = ["idle", "countdown", "preparing", "recording", "finalizing", "done", "error"];
    expect(phases.map(phaseLabel)).toEqual(["Prêt", "Compte à rebours", "Préparation du plein écran…", "Enregistrement en cours", "Finalisation de la vidéo…", "Terminé", "Erreur"]);
  });

  it("allows a new recording only when none is under way", () => {
    expect(["idle", "done", "error"].map((p) => busy(p as Phase))).toEqual([false, false, false]);
    expect(["countdown", "preparing", "recording", "finalizing"].map((p) => busy(p as Phase))).toEqual([true, true, true, true]);
  });

  it("hides what could be filmed only while the full screen is shown for the camera", () => {
    expect((["countdown", "preparing", "recording", "finalizing"] as Phase[]).map(filming)).toEqual([false, true, true, false]);
  });
});
