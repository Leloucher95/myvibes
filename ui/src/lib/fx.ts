import type { Profile } from "./appearance.svelte";

/** What the user allows. A toggle can only switch an effect off, never above what the profile gives. */
export type FxToggles = { video: boolean; animations: boolean; blur: boolean };
export const DEFAULT_FX: FxToggles = { video: true, animations: true, blur: true };

/**
 * Effects actually applied: performance profile, then the automatic reduction steps
 * (`DEGRADE_STEPS`: 1 = lower frame rate, 2 = video → image, 3 = no blur, 4 = no animation),
 * then the user's toggles.
 */
export function effectiveFx(profile: Profile, degrade: number, t: FxToggles) {
  const eco = profile === "eco";
  return {
    video: !eco && degrade < 2 && t.video,
    animate: !eco && degrade < 4 && t.animations,
    blur: !eco && degrade < 3 && t.blur,
    fps: (profile === "immersif" && degrade === 0 ? 60 : 30) as 30 | 60,
  };
}
