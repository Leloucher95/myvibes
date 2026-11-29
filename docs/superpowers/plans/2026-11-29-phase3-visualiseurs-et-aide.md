# Phase 3 — Visualiseurs et aide contextuelle : Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Eight visualizer styles driven only by what the Rust engine measures (spectrum, waveform, level), user settings for them, and a three-level contextual help component.

**Architecture:** The existing analyzer thread emits one `Analysis` frame (48 bands + 128-point waveform + level/peak + bass/mid/treble) about 30 times per second while a visualizer is on screen. The UI shares one refcounted subscription, resamples/smooths frames with pure helpers and draws on a 2D canvas (no WebGL, no rAF loop when nothing plays). Help texts are data (`help/texts.ts`) shown by one `Help` component (bits-ui Popover).

**Tech Stack:** Rust (rustfft, already present), Svelte 5 runes, bits-ui, canvas 2D, vitest.

**Spec:** `C:\Users\zBOOK\Downloads\Prompt_global_My_Vibes.txt` §8, §12 (visualizer lines), §15 ; `docs/superpowers/plans/2026-11-29-roadmap-univers.md` (phase 3) ; `CLAUDE.md`.

## Global Constraints

- No simulated audio analysis: nothing moves unless a frame came from Rust (CLAUDE.md rule 1, prompt §8). Paused/stopped = empty canvas + the existing idle sentence.
- Styles only through design tokens; canvas colours are read from tokens or from the user's own colour settings (rule 4).
- Keyboard-usable, visible focus, AA contrast (rule 8). `prefers-reduced-motion` pauses the visualizer.
- Must stay fluid on the HP 250 G7 (UHD 620): canvas 2D only, particle counts capped by detail level and profile. No performance figure is announced.
- UI text in French; code, identifiers and commits in English.
- No new Tauri command (settings go through `getSetting`/`setSetting`); the dev mock gains the new event.
- One crate, no new dependency.

## Review Focus

1. Two visualizers mounted at once (Home widget + immersive mode): closing one must not stop the other's frames.
2. Frames with missing fields, NaN or wrong lengths (old event, engine restart): no exception, nothing drawn.
3. Corrupted `viz.settings` JSON or out-of-range values: defaults/clamped, never a crash.
4. Canvas of 0×0 px (hidden widget, zone being resized): every style returns without throwing.
5. Animations off (Économie profile, automatic reduction, user toggle) and reduced motion: simplified or paused, never the full style.

---

### Task 1: Analysis frame in the engine

**Files:** Modify `src-tauri/src/audio/dsp.rs`, `src-tauri/src/audio/mod.rs`, `src-tauri/src/lib.rs`, `ui/src/lib/api.ts`.

**Interfaces — Produces:**
- `dsp::Analysis { bands: Vec<f32>, wave: Vec<f32>, level: f32, peak: f32, bass: f32, mid: f32, treble: f32 }` (Serialize, camelCase, Default, Clone, PartialEq).
- `Analyzer::analyze(&mut self, samples: &[f32], rate: f32) -> Analysis` — `bands` = `self.bands(samples, rate, 48)`; `wave` = last 1024 samples reduced to 128 points (per chunk of 8, the sample of largest magnitude, sign kept, clamped to −1..1); `level`/`peak` = RMS / max |x| of those 1024 samples on a dB scale mapped to 0..1 (`(dB + 60) / 60`, clamped); `bass`/`mid`/`treble` = mean of the bands whose centre frequency is < 250 Hz, 250–4000 Hz, > 4000 Hz. Fewer than 2048 samples → `Analysis::default()` with 48 zero bands and 128 zero wave points.
- `Event::Analysis(Analysis)` replaces `Event::Spectrum`; Tauri event `player://analysis`; `Cmd::Spectrum` is renamed `Cmd::Analysis { on }` (UI message `{ type: "analysis", on }`).

- [ ] **Step 1: failing tests** in `dsp.rs` tests:
  - `analysis_of_a_low_tone`: `analyze(&sine(60.0, 44_100, 0.2), 44_100.0)` → `bands.len() == 48`, `wave.len() == 128`, `bass > mid`, `bass > treble`, `0.7 < level && level < 0.85` (sine at 0.25 amplitude: RMS −15 dBFS → 0.75), `peak >= level`, every `wave` value within −0.26..0.26 and `wave` max > 0.2.
  - `analysis_of_a_high_tone`: 8 kHz → `treble > bass`.
  - `analysis_without_enough_samples`: 100 samples → 48 zero bands, 128 zero points, `level == 0.0`.
- [ ] **Step 2:** `cargo test --lib analysis_` → FAIL (no `analyze`).
- [ ] **Step 3:** implement; rename the event/command; update `lib.rs` and `api.ts`.
- [ ] **Step 4:** `cargo test --lib dsp` → PASS; `cargo clippy --all-targets -- -D warnings` clean.
- [ ] **Step 5:** commit `feat: analysis frame (spectrum, waveform, levels)`.

### Task 2: Shared subscription and visualizer settings

**Files:** Create `ui/src/lib/viz/analysis.ts`, `ui/src/lib/viz/analysis.test.ts`, `ui/src/lib/viz/settings.ts`, `ui/src/lib/viz/settings.test.ts`, `ui/src/lib/viz/store.svelte.ts`. Modify `ui/src/lib/devMock.ts`, `ui/src/App.svelte` (call `initViz()`).

**Interfaces — Produces:**
- `analysis.ts`: `interface Frame { bands: number[]; wave: number[]; level: number; peak: number; bass: number; mid: number; treble: number }`; `sanitizeFrame(v: unknown): Frame | null` (null unless `bands` and `wave` are non-empty arrays; non-finite numbers become 0, values clamped to 0..1, wave to −1..1); `createHub(start: () => void, stop: () => void): { add(cb: (f: Frame | null) => void): () => void; push(v: unknown): void }` (start on first listener, stop when the last leaves; `push` sanitizes; an empty payload pushes `null` = "nothing playing"); `watchAnalysis(cb): () => void` wired to `player://analysis` and `player({ type: "analysis", on })`.
- `settings.ts`: `STYLES` (ids `bars | wave | circle | spectrum | vu | particles | holo | minimal`, French labels « Barres de fréquences », « Onde audio », « Cercle réactif », « Spectre », « Vumètre analogique », « Particules », « Holographique », « Minimaliste »), `VizSettings { style, intensity (0.5–2), speed (0.25–2), size (0.4–1), reactivity (0–1), detail: "low" | "medium" | "high", colors: "theme" | "duo" | "rainbow", colorA, colorB }`, `DEFAULT_VIZ` (bars, 1, 1, 1, 0.6, medium, theme, `#8b6cff`, `#3ddc97`), `DETAIL = { low: { bands: 16, wave: 48, particles: 40 }, medium: { bands: 32, wave: 96, particles: 90 }, high: { bands: 48, wave: 128, particles: 160 } }`, `parseViz(raw: string | null): VizSettings`, `effectiveViz(s, env: { profile: Profile; animate: boolean; reducedMotion: boolean }): { paused: boolean; style: VizStyle; detail: Detail; every: number }`:
  - `reducedMotion` → `paused: true`;
  - `!animate` → style `minimal`, detail `low`, `every: 3`;
  - profile `equilibre` → detail capped at `medium`, `every: 1`; `immersif` → as set.
- `store.svelte.ts`: `viz = $state({ settings })`, `initViz()`, `setViz(patch: Partial<VizSettings>)` (setting key `viz.settings`).

- [ ] **Step 1: failing tests**
  - `analysis.test.ts`: hub starts once for two listeners, does not stop when one leaves, stops when the last leaves, restarts on a new listener; `sanitizeFrame({bands:[0.5, NaN, 2], wave:[-3, 0.2], level: Infinity})` → bands `[0.5, 0, 1]`, wave `[-1, 0.2]`, level 0, bass 0; `sanitizeFrame([])`, `sanitizeFrame(null)`, `sanitizeFrame({bands: []})` → null.
  - `settings.test.ts`: `parseViz(null)` and `parseViz("{oops")` → `DEFAULT_VIZ`; `parseViz('{"style":"lasers","intensity":9,"size":0,"colorA":"red","detail":"ultra"}')` → style `bars`, intensity 2, size 0.4, colorA default, detail `medium`; effectiveViz cases above (4 cases).
- [ ] **Step 2:** `pnpm test viz` → FAIL.
- [ ] **Step 3:** implement; dev mock emits a frame every 33 ms while its state is playing (bands from a few moving sines — mock data, clearly dev-only) and answers `{ type: "analysis" }`.
- [ ] **Step 4:** `pnpm test`, `pnpm check` → PASS.
- [ ] **Step 5:** commit `feat: shared analysis subscription and visualizer settings`.

### Task 3: Eight renderers and the Visualizer component

**Files:** Create `ui/src/lib/viz/math.ts`, `ui/src/lib/viz/math.test.ts`, `ui/src/lib/viz/draw.ts`, `ui/src/lib/viz/draw.test.ts`. Rewrite `ui/src/lib/Visualizer.svelte`.

**Interfaces — Consumes:** Task 2. **Produces:**
- `math.ts`: `resample(v: number[], n: number): number[]` (max per bucket; `n >= v.length` returns a copy), `ease(prev: number[], next: number[], reactivity: number): number[]` (`k = 0.15 + 0.85 * reactivity`, missing prev = next), `needle(level: number): number` (radians, −0.87 at 0 → +0.87 at 1), `mixHex(a: string, b: string, t: number): string`, `colorAt(mode, i, n, o: { accent: string; a: string; b: string }): string` (theme → accent; duo → `mixHex`; rainbow → `hsl(h 80% 60%)` with h from 260 down to 0).
- `draw.ts`: `interface DrawOpts { style: VizStyle; intensity: number; speed: number; size: number; detail: Detail; colors: ColorMode; accent: string; dim: string; text: string; a: string; b: string }`, `interface DrawState { t: number; peaks: number[]; parts: { x: number; y: number; vx: number; vy: number; life: number }[] }`, `newState(): DrawState`, `draw(ctx: CanvasRenderingContext2D, f: Frame, w: number, h: number, o: DrawOpts, st: DrawState): void` dispatching to one function per style. Each style returns immediately when `w < 8 || h < 8`.
  - bars: bars + falling peak caps; wave: stroked waveform, line width from level; circle: radial bars around a disc whose radius follows bass; spectrum: filled smooth curve with a brighter stroke; vu: dial arc, graduations, needle from `needle(level)`, peak marker, label « dB »; particles: spawned in proportion to bass, sized by treble, capped by `DETAIL[detail].particles`; holo: three stacked translucent spectrum lines in perspective with scanlines; minimal: one centred line whose length follows level, with three dots for bass/mid/treble.
- `Visualizer.svelte`: props `{ style?: VizStyle }` (override used later by themes); subscribes with `watchAnalysis`; applies `effectiveViz`; states: playing (canvas), idle sentence (existing copy), reduced motion (« Animations réduites dans Windows : visualiseur en pause. »), simplified badge none.

- [ ] **Step 1: failing tests**
  - `math.test.ts`: `resample([0.1,0.9,0.2,0.4],2)` → `[0.9,0.4]`; `ease([0],[1],1)` → `[1]`, `ease([0],[1],0)` → `[0.15]`, `ease([],[0.3],0.5)` → `[0.3]`; `needle(0) < 0 < needle(1)` and `needle(0.5) === 0`; `mixHex("#000000","#ffffff",0.5)` → `#808080`; `colorAt("theme",…)` returns the accent.
  - `draw.test.ts` with a recording fake context: for every style × (normal frame, all-zero frame) at 320×160 → no throw, and the normal frame calls `fill`, `fillRect` or `stroke` at least once; for every style at 0×0 → no drawing call at all.
- [ ] **Step 2:** `pnpm test viz` → FAIL.
- [ ] **Step 3:** implement.
- [ ] **Step 4:** `pnpm test`, `pnpm check` → PASS; preview check of the 8 styles at http://localhost:5173.
- [ ] **Step 5:** commit `feat: eight visualizer styles`.

### Task 4: Three-level contextual help

**Files:** Create `ui/src/lib/help/texts.ts`, `ui/src/lib/help/texts.test.ts`, `ui/src/lib/help/store.svelte.ts`, `ui/src/lib/ui/Help.svelte`. Modify `ui/src/App.svelte` (`initHelp()`).

**Interfaces — Produces:**
- `texts.ts`: `type HelpLevel = "beginner" | "intermediate" | "advanced"`, `LEVELS` (labels « Débutant », « Intermédiaire », « Avancé »), `interface HelpText { title: string; short: string; beginner: string; intermediate: string; advanced: string }`, `HELP` with ids `viz.style`, `viz.intensity`, `viz.speed`, `viz.size`, `viz.reactivity`, `viz.detail`, `viz.colors`, `look.blur`, `look.opacity`, `look.glass`, `look.motion`, `perf.profile`, `lyrics.offset`; `type HelpId = keyof typeof HELP`. Each entry says what the setting is for, what it changes, what raising/lowering does, the cost (performance: qualitative only, no figure) and, at the advanced level, units, bounds and dependencies taken from the code.
- `store.svelte.ts`: `help = $state({ level: "beginner" as HelpLevel })`, `initHelp()`, `setHelpLevel(l)` (setting `help.level`).
- `Help.svelte`: props `{ id: HelpId }`; an info `IconButton` (label « Aide : <title> ») opening a bits-ui `Popover` on click, and on mouse hover (closes on leave unless it was clicked); content = title, `short`, a radio group of the three levels (changes the global level), the text of the current level. Esc closes and returns focus to the button.

- [ ] **Step 1: failing test** `texts.test.ts`: every entry has a non-empty title, `short` ≤ 160 characters, three level texts of at least 60 characters, all different from each other; no text contains a digit followed by « % de CPU », « ips » or « ms de » (no unmeasured figure).
- [ ] **Step 2:** `pnpm test texts` → FAIL.
- [ ] **Step 3:** implement.
- [ ] **Step 4:** `pnpm test`, `pnpm check` → PASS.
- [ ] **Step 5:** commit `feat: contextual help with three levels`.

### Task 5: Settings section, wiring and docs

**Files:** Create `ui/src/lib/VisualizerSettings.svelte`. Modify `ui/src/lib/views/Settings.svelte`, `ui/src/lib/AppearanceSettings.svelte`, `ui/src/lib/LyricsView.svelte`, `ui/src/lib/CommandPalette.svelte`, `CLAUDE.md`, `docs/ARCHITECTURE.md`, `docs/superpowers/plans/2026-11-29-roadmap-univers.md`.

**Interfaces — Consumes:** Tasks 2–4.

- [ ] **Step 1:** `VisualizerSettings.svelte`: heading « Visualiseur », live preview (`<Visualizer />` in a fixed-height box), `Select` for the style and the detail level, sliders (house `Slider` or range inputs as the neighbouring sections do) for intensity, speed, size, reactivity, colour mode `Select` plus two colour inputs when the mode is « Deux couleurs », a « Réinitialiser » button; each control has its `<Help id=… />`. A sentence states that the visualizer shows the real signal and stays still when nothing plays.
- [ ] **Step 2:** Settings view: add the section and a « Niveau des explications » `Select` (three levels); add `<Help>` to blur, opacity, glass, motion speed and performance profile in the appearance settings and to the lyrics offset tools; palette action « Réglages du visualiseur ».
- [ ] **Step 3:** `pnpm check`, `pnpm test`, `.claude/skills/impeccable/scripts/impeccable detect --json --changed` → clean; preview check: change each setting and see the preview react; keyboard: Tab reaches every control, Esc closes the help.
- [ ] **Step 4:** docs: CLAUDE.md (visualizer and help lines), ARCHITECTURE.md (analysis frame, viz modules, `Select`, `glass` token, Help), roadmap table (plan file names for phases 2 and 3).
- [ ] **Step 5:** commit `feat: visualizer settings and help wiring`.
