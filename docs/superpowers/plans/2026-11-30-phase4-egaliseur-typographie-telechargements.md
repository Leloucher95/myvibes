# Phase 4 — Égaliseur expliqué, typographie, téléchargements lisibles : Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Explain every equalizer control and add a true before/after comparison; let the user choose fonts, size, weight, spacing and line height from fonts that are really installed; make the download queue readable (counters, sizes).

**Architecture:** The equalizer, its presets and the download queue already exist and are kept. The comparison is a non-persisted bypass flag in the audio thread. Typography is a user setting applied as CSS variables on `<body>` (themes keep writing their tokens on `<html>`, so neither erases the other). Download texts come from pure functions.

**Tech Stack:** Rust (existing `audio::dsp`), Svelte 5 runes, `ui/Help.svelte` + `help/texts.ts` (phase 3), vitest.

**Spec:** `C:\Users\zBOOK\Downloads\Prompt_global_My_Vibes.txt` §9, §10, §14 ; `docs/superpowers/plans/2026-11-29-roadmap-univers.md` (phase 4) ; `CLAUDE.md`.

## Global Constraints

- Keep the existing equalizer, presets and download system (prompt §9, §14: « ne pas remplacer inutilement »).
- Only bands that exist in the real equalizer are described (10 bands: 31, 62, 125, 250, 500 Hz, 1, 2, 4, 8, 16 kHz; 5 bands: 60, 250 Hz, 1, 4, 12 kHz). No « médiums » control: there is none.
- No curve is presented as ideal for everyone.
- No invented speed, size or remaining time: shown only when yt-dlp reported them.
- A font is offered only after it was detected on this computer; a fallback chain always follows it.
- Styles through tokens only; keyboard, visible focus, AA; UI text in French, code in English.
- The audio thread never blocks on the UI; nothing here stops or restarts playback.
- No new dependency, no new Tauri command (settings through `getSetting`/`setSetting`; the player message list gains `eqBypass`).

## Review Focus

1. Leaving the settings screen (or reloading the WebView) while « Comparer » is on: the equalizer must not stay silently bypassed.
2. A stored font that is no longer installed (font removed, settings copied to another PC): readable fallback, no broken layout.
3. Corrupted `typo.settings` JSON or out-of-range values: defaults/clamped.
4. A font name typed by the user containing quotes, semicolons or braces: rejected, never written into a style.
5. Download jobs without a known total size, speed or remaining time: nothing invented, no « NaN » or « 0 Ko ».

---

### Task 1: Before/after bypass in the engine

**Files:** Modify `src-tauri/src/audio/dsp.rs`, `src-tauri/src/audio/mod.rs`, `ui/src/lib/api.ts`, `ui/src/lib/devMock.ts`.

**Interfaces — Produces:** `SharedEq.bypass: AtomicBool` (read by `Equalizer` at each frame start; while set the signal passes through untouched, exactly as when the equalizer is disabled); `Cmd::EqBypass { on: bool }` (JSON `{ type: "eqBypass", on }`), never persisted.

- [ ] **Step 1: failing test** `bypassed_eq_is_bit_exact` in `dsp.rs`: an enabled EQ with +6 dB at 1 kHz changes a 1 kHz sine; after `shared.bypass.store(true)` a fresh pass over the same input equals the input sample for sample; after `store(false)` it is changed again.
- [ ] **Step 2:** `cargo test --lib bypassed` → FAIL (no field).
- [ ] **Step 3:** implement; `Cmd::EqBypass` handled in the worker; `api.ts` type; dev mock ignores it.
- [ ] **Step 4:** `cargo test --lib dsp`, clippy → PASS.
- [ ] **Step 5:** commit `feat: non-persisted equalizer bypass for before/after`.

### Task 2: Equalizer explanations and comparison

**Files:** Create `ui/src/lib/eq.ts`, `ui/src/lib/eq.test.ts`. Modify `ui/src/lib/AudioSettings.svelte`, `ui/src/lib/help/texts.ts`.

**Interfaces — Produces:** `eq.ts`: `FREQS` (moved from the component), `bandNote(freq: number): string` (French note of the nearest described band on a log scale: 31 « infra-graves : plus ressenties qu'entendues », 62 « grondement et profondeur des basses », 125 « corps et puissance des basses », 250 « chaleur et épaisseur du son », 500 « corps des instruments et des voix », 1000 « présence générale des instruments », 2000 « intelligibilité et articulation des voix », 4000 « détails et netteté », 8000 « brillance et définition », 16000 « air et sensation d'ouverture »), `bandName(freq)` (« 62 Hz », « 1 kHz »), `fmtDb(v)` (« +3,0 dB », « 0,0 dB », « −2,5 dB »). Help ids `eq.preamp`, `eq.bass`, `eq.treble`, `eq.bands`, `eq.compare`, `eq.presets`.

- [ ] **Step 1: failing tests** `eq.test.ts`: every frequency of both layouts has a non-empty note; `bandNote(60)` is the 62 Hz note and `bandNote(12000)` the 16 kHz one; `bandName(1000) === "1 kHz"`, `bandName(62) === "62 Hz"`; `fmtDb(3) === "+3,0 dB"`, `fmtDb(0) === "0,0 dB"`, `fmtDb(-2.5) === "−2,5 dB"`. `texts.test.ts` already covers the new help entries.
- [ ] **Step 2:** `pnpm test eq` → FAIL.
- [ ] **Step 3:** implement. In `AudioSettings.svelte`:
  - preamp, bass and treble: name, value with unit, one short explanation in brackets, `<Help>`;
  - bands: the note of the band under the pointer or focus is shown in a line under the sliders (and as each slider's `title`); `<Help id="eq.bands">`;
  - « Comparer : sans égaliseur » toggle button (`aria-pressed`), enabled only when the equalizer is on; sends `eqBypass`; switched off when the component is destroyed and when the equalizer is disabled;
  - sentence: « Aucune courbe n'est idéale pour tout le monde : le résultat dépend du casque, des enceintes, de la musique et de vos goûts. »;
  - `<Help id="eq.presets">` next to the preset list.
- [ ] **Step 4:** `pnpm test`, `pnpm check` → PASS; preview check.
- [ ] **Step 5:** commit `feat: explained equalizer with before/after comparison`.

### Task 3: Typography settings

**Files:** Create `ui/src/lib/typo.ts`, `ui/src/lib/typo.test.ts`, `ui/src/lib/typo.svelte.ts`, `ui/src/lib/TypographySettings.svelte`. Modify `ui/src/lib/tokens/tokens.css`, `ui/src/app.css`, `ui/src/lib/LyricsView.svelte`, `ui/src/lib/views/Settings.svelte`, `ui/src/lib/CommandPalette.svelte`, `ui/src/App.svelte`, `ui/src/lib/help/texts.ts`.

**Interfaces — Produces:**
- tokens: `--font-lyrics: var(--font-ui)`, `--font-weight: 400`, `--letter-spacing: 0em`, `--line-height: 1.4` (body uses them; lyric lines use `--font-lyrics`).
- `typo.ts`: `TypoSettings { ui: string; display: string; lyrics: string; size: number | null; weight: number; spacing: number; line: number; extra: string[] }` ("" = the theme's font, `size: null` = the theme's size); `DEFAULT_TYPO`; `CANDIDATES` (common Windows fonts); `validFontName(name): boolean` (letters, digits, spaces and hyphens only, 1–60 characters); `fontAvailable(name, width: (font: string) => number): boolean` (the test text measured in `"name", monospace` vs `monospace`, and in `"name", serif` vs `serif`: available when either differs); `parseTypo(raw)` (size 12–20, weight 300–700 by 100, spacing −0.02–0.1 em, line 1.2–1.8, invalid font names dropped); `fontStack(name)` (`"name", "Segoe UI Variable Text", "Segoe UI", system-ui, sans-serif`); `typoVars(t): Record<string, string>` (only the variables that differ from the theme).
- `typo.svelte.ts`: `typo = $state({ settings, installed: string[] })`, `initTypo()` (loads `typo.settings`, detects installed fonts once with a canvas, applies), `setTypo(patch, store = true)`, `addFont(name): boolean`.
- Help ids `typo.spacing`, `typo.line`.

- [ ] **Step 1: failing tests** `typo.test.ts`: `parseTypo(null)`/garbage → defaults; clamping (`size: 99` → 20, `weight: 450` → 500 (nearest hundred), `spacing: 5` → 0.1, `line: 0` → 1.2); `ui: 'Arial"; } body { display:none'` → `""`; `fontAvailable` true when the fake measure differs for the named font and false when it equals the fallback for both; `validFontName` cases; `typoVars(DEFAULT_TYPO)` → `{}`; `typoVars({ ...DEFAULT_TYPO, lyrics: "Georgia", size: 16 })` → `--font-lyrics` starting with `"Georgia", ` and `--font-size-base: 16px`.
- [ ] **Step 2:** `pnpm test typo` → FAIL.
- [ ] **Step 3:** implement; variables are written on `document.body.style` (the theme writes on `<html>`). `TypographySettings.svelte`: three `Select` (Interface, Titres, Paroles; first option « Celle du thème »), a field « Autre police installée » + « Ajouter » (message « Cette police n'est pas installée sur cet ordinateur. » when not detected), sliders for size, weight, letter spacing, line height with their values, live preview (a title, a paragraph, a lyric line), « Réinitialiser ».
- [ ] **Step 4:** `pnpm test`, `pnpm check`, detector → PASS; preview check.
- [ ] **Step 5:** commit `feat: typography settings with installed fonts`.

### Task 4: Readable downloads

**Files:** Create `ui/src/lib/dlText.ts`, `ui/src/lib/dlText.test.ts`. Modify `ui/src/lib/views/Downloads.svelte`, `ui/src/lib/DownloadSettings.svelte`, `ui/src/lib/help/texts.ts`, `ui/src/lib/format.ts` (+ test).

**Interfaces — Produces:** `format.ts`: `formatBytes(b: number): string` (the view's local `size`, moved; "" for 0, NaN or negative); `dlText.ts`: `queueSummary(jobs: Pick<Job, "status">[], parallel: number): string` (« 2 en cours · 3 en attente · 1 en pause — jusqu'à 3 à la fois », parts with a zero count omitted, « Rien en cours. » when empty), `progressLine(j: Job): string` (status label, format, « 12,4 Mo sur 31,0 Mo » when the total is known, speed and « reste m:ss » only when both speed and eta are positive and finite). Help id `downloads.parallel`.

- [ ] **Step 1: failing tests**: `formatBytes` (0 → "", 1500 → "2 Ko", 12_400_000 → "12.4 Mo" as today, NaN → ""); `queueSummary` (mixed, only queued, empty); `progressLine` for a job with size 0 and speed 0 (no size, no speed text), with total only, with everything, with `eta: NaN`.
- [ ] **Step 2:** `pnpm test dlText format` → FAIL.
- [ ] **Step 3:** implement; the view shows the summary under « File », the new progress line, and in the history the size when known and how long ago it finished; `<Help id="downloads.parallel">` next to « Téléchargements simultanés ».
- [ ] **Step 4:** `pnpm test`, `pnpm check` → PASS.
- [ ] **Step 5:** docs (CLAUDE.md, ARCHITECTURE.md, roadmap table) and commit `feat: readable download queue`.
