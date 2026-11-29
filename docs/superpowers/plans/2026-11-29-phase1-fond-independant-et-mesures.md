# Phase 1 — Fond indépendant du thème et écran de mesures — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Let the user combine any interface theme with any background scene (and save the combination), switch video / animations / blur off independently of the performance profile, and read real CPU / memory / frame measurements in the app.

**Architecture:** The background stops being read from the active theme: a separate *scene choice* (persisted setting) resolves to a concrete background, defaulting to "follow the theme". Personal scenes are files copied into `data_dir/scenes/` by a Rust module. Effective visual effects are computed by one pure function from (profile, auto-degrade level, user toggles). A Rust command samples the app's own process tree (app + its WebView2 children) with `sysinfo`; the UI overlay adds frame timing it measures itself.

**Tech Stack:** Rust (Tauri 2.12 commands, `sysinfo`), Svelte 5 runes, vitest.

**Spec:** `C:\Users\zBOOK\Downloads\Prompt_global_My_Vibes.txt` §3, §12 (toggles, pause when hidden), §17 (measurement support); roadmap `docs/superpowers/plans/2026-11-29-roadmap-univers.md`.

## Global Constraints

- CLAUDE.md applies: styles only through `ui/src/lib/tokens` tokens; every Tauri command touching disk is `async` with blocking work in `spawn_blocking`; never move/rename/delete a user's audio file; UI text in French, code in English.
- Choosing a scene must not change the theme; changing the theme must not reset the chosen scene (§3, verbatim intent).
- Eco profile caps everything: a user toggle can switch an effect **off**, never on beyond what the profile allows (§12 "La détection automatique doit être prudente et laisser l'utilisateur reprendre le contrôle manuel" → the manual choice is the profile itself).
- No GPU figure is shown: nothing reliable is available (§17 "Ne pas … simuler").
- Personal scene files: images `jpg jpeg png webp avif`, videos `mp4 webm`, 300 MB max (same lists and limit as `themes.rs` `IMAGE_EXT`, `VIDEO_EXT`, `theme_add_asset`).
- New Tauri commands are added to `ui/src/lib/devMock.ts` (CLAUDE.md).

## Review Focus

1. A saved preset or scene choice points to a theme or scene file that no longer exists → falls back to "follow the theme", no blank screen, no error loop (tests in Task 2 and Task 3).
2. A chosen video fails to decode → the scene's fallback image, else the theme's generated background, shows (manual check in Task 3, error path already in `Background.svelte` `videoFailed`).
3. Theme switch while a scene is chosen keeps the scene, and scene switch keeps the theme (test in Task 3).
4. Eco profile with every toggle on still shows a still image and no blur (test in Task 1).
5. Window minimized or hidden → background video paused and canvas loop stopped; the measurement overlay stops sampling (manual check in Task 7, code in Tasks 3 and 7).

---

### Task 1: Effective visual effects (profile × degrade × user toggles)

**Files:**
- Create: `ui/src/lib/fx.ts`, `ui/src/lib/fx.test.ts`
- Modify: `ui/src/lib/appearance.svelte.ts` (`applyProfile`, `initAppearance`, new `setFx`), `ui/src/lib/Background.svelte` (lines 7-9: `still`, `videoOff`, `fps`)

**Interfaces:**
- Produces: `type FxToggles = { video: boolean; animations: boolean; blur: boolean }`; `DEFAULT_FX: FxToggles` (all `true`); `effectiveFx(profile: Profile, degrade: number, t: FxToggles): { video: boolean; animate: boolean; blur: boolean; fps: 30 | 60 }`; in appearance: `look.fx: FxToggles`, `setFx(t: FxToggles): Promise<void>` (persists JSON in setting `fx.toggles`).

- [ ] **Step 1: Write the failing tests** in `fx.test.ts`:
  - `effectiveFx("immersif", 0, DEFAULT_FX)` → `{ video: true, animate: true, blur: true, fps: 60 }`
  - `effectiveFx("equilibre", 0, DEFAULT_FX).fps` → `30`
  - `effectiveFx("eco", 0, DEFAULT_FX)` → `{ video: false, animate: false, blur: false, fps: 30 }` (Review Focus 4)
  - `effectiveFx("immersif", 0, { video: false, animations: true, blur: true }).video` → `false`
  - degrade mapping follows `DEGRADE_STEPS`: degrade ≥ 1 → fps 30; ≥ 2 → video false; ≥ 3 → blur false; ≥ 4 → animate false.
- [ ] **Step 2: Run** `pnpm test` → FAIL (module missing).
- [ ] **Step 3: Implement `effectiveFx`** in `fx.ts` (pure, no imports from Svelte files; import `Profile` as a type only).
- [ ] **Step 4: Wire it:** `applyProfile` sets `no-blur` from `effectiveFx(...).blur`; `Background.svelte` derives `still = !fx.animate`, `videoOff = !fx.video`, `fps = fx.fps`; `initAppearance` loads `fx.toggles` (invalid JSON → `DEFAULT_FX`).
- [ ] **Step 5: Run** `pnpm test` and `pnpm check` → all pass.
- [ ] **Step 6: Commit** `feat: independent video/animation/blur toggles capped by the profile`.

### Task 2: Personal scenes on disk (Rust)

**Files:**
- Create: `src-tauri/src/scenes.rs`
- Modify: `src-tauri/src/lib.rs` (`mod scenes;`, register commands), `src-tauri/src/themes.rs` (make `IMAGE_EXT`, `VIDEO_EXT`, `safe_file` `pub(crate)`)

**Interfaces:**
- Produces (serde camelCase): `struct Scene { id: String, name: String, kind: String /* "image" | "video" */, path: String, fallback_path: Option<String> }`; commands `scenes_list() -> Vec<Scene>`, `scene_add(path: String, name: Option<String>) -> Scene`, `scene_set_fallback(id: String, path: String) -> Scene`, `scene_delete(id: String) -> ()`. Storage: `data_dir/scenes/<id>/` holding the media file, optional `fallback.<ext>`, and `scene.json` `{ "name": … }`. `id` = lowercase ASCII slug of the file stem + `-` + 6 hex chars of a SHA-256 of the source path and time (unique, `[a-z0-9-]` only).

- [ ] **Step 1: Write failing tests** in `scenes.rs` `mod tests` (temp dir, no AppHandle — put the logic in `fn add_in(dir: &Path, src: &Path, name: Option<&str>) -> Result<Scene, String>`, `fn list_in(dir: &Path) -> Vec<Scene>`, `fn delete_in(dir: &Path, id: &str) -> Result<(), String>`):
  - `adds_and_lists_a_video_scene`: copy `tests/fixtures/tone.wav` renamed `clip.mp4` → `add_in` → `list_in` returns one scene, `kind == "video"`, its file exists under `dir/<id>/`.
  - `rejects_unknown_extensions_and_ids`: `add_in` with `x.exe` → `Err`; `delete_in(dir, "../x")` → `Err`; `delete_in(dir, "a/b")` → `Err`.
  - `delete_removes_only_its_folder`: two scenes, delete one → the other is still listed.
  - `list_skips_broken_folders`: a folder without media → not listed, no panic (Review Focus 1).
- [ ] **Step 2: Run** `cd src-tauri && cargo test scenes` → FAIL.
- [ ] **Step 3: Implement** the three `*_in` functions and the four async commands (`spawn_blocking`, dir = `app.state::<AppState>().data_dir.join("scenes")`). Size limit 300 MB; ids validated `[a-z0-9-]{1,64}` before any path join; `scene_set_fallback` accepts images only, stored as `fallback.<ext>`.
- [ ] **Step 4: Run** `cargo test scenes`, `cargo clippy --all-targets -- -D warnings` → pass.
- [ ] **Step 5: Commit** `feat: personal background scenes stored in the data folder`.

### Task 3: Scene choice, resolution and the background layer

**Files:**
- Create: `ui/src/lib/scene.svelte.ts`, `ui/src/lib/scene.test.ts`
- Modify: `ui/src/lib/Background.svelte` (`bg` and media URLs come from `resolveScene`), `ui/src/lib/appearance.svelte.ts` (`backgroundUrl`/`fallbackUrl` stay for the theme editor only)

**Interfaces:**
- Consumes: `ThemeEntry`, `look` (appearance), `Scene` shape from Task 2, `fileSrc` (api.ts).
- Produces: `type SceneChoice = { kind: "theme" } | { kind: "generated"; preset: string; tint: string | null } | { kind: "themeBg"; themeId: string } | { kind: "file"; sceneId: string }`; `type ResolvedBg = { type: "generated" | "image" | "video"; preset: string | null; tint: string | null; url: string | null; fallbackUrl: string | null }`; `resolveScene(choice: SceneChoice, activeTheme: ThemeEntry | null, themes: ThemeEntry[], scenes: Scene[]): ResolvedBg` (pure); store `sceneState = { choice: SceneChoice; scenes: Scene[] }`; `setScene(c: SceneChoice): Promise<void>` (setting `scene.choice`), `refreshScenes(): Promise<void>`, `initScene(): Promise<void>`; `scenesApi = { list, add(path, name?), setFallback(id, path), remove(id) }`.

- [ ] **Step 1: Write failing tests** in `scene.test.ts` with two fake `ThemeEntry` values (`a`: generated `aurora`, `b`: video with `backgroundPath`) and one fake `Scene`:
  - `{kind:"theme"}` with active `a` → `{ type: "generated", preset: "aurora", … }`.
  - `{kind:"themeBg", themeId:"b"}` with active `a` → `type: "video"`; the same choice with active `b` gives the same result (Review Focus 3: theme switch keeps the scene).
  - `{kind:"file", sceneId:"missing"}` → same result as `{kind:"theme"}` (Review Focus 1).
  - `{kind:"themeBg", themeId:"deleted"}` → same as `{kind:"theme"}`.
  - `{kind:"generated", preset:"stars", tint:"#ff0000"}` → `preset "stars"`, `tint "#ff0000"`; an unknown preset → `"none"`.
- [ ] **Step 2: Run** `pnpm test` → FAIL.
- [ ] **Step 3: Implement** `resolveScene` and the store (`initScene` parses `scene.choice`; invalid JSON → `{kind:"theme"}`); call `initScene()` from `App.svelte` `onMount` after `initAppearance()`. `Background.svelte` reads `resolveScene(sceneState.choice, active(), look.themes, sceneState.scenes)`; the `<video>` gets `pause()` when `document.hidden` (Review Focus 5) and plays again when visible; on `error` it shows `fallbackUrl`, else falls back to the theme's generated preset.
- [ ] **Step 4: Run** `pnpm test`, `pnpm check` → pass.
- [ ] **Step 5: Commit** `feat: background scene chosen independently of the theme`.

### Task 4: Presets "thème + fond"

**Files:**
- Create: `ui/src/lib/combos.svelte.ts`, `ui/src/lib/combos.test.ts`

**Interfaces:**
- Consumes: `SceneChoice`, `setScene` (Task 3), `setTheme`, `FxToggles`/`setFx` (Task 1).
- Produces: `type Combo = { name: string; themeId: string; scene: SceneChoice; fx?: FxToggles }`; `parseCombos(raw: string | null): Combo[]` (pure: drops entries with a non-string or empty `name` or `themeId`, dedupes by `name` keeping the last, max 50); store `combos: Combo[]`; `saveCombo(name: string): Promise<void>` (captures current theme, scene, fx; same name replaces), `applyCombo(c: Combo): Promise<void>` (unknown `themeId` → theme `""`, scene still applied), `deleteCombo(name: string): Promise<void>`; setting key `combos`.

- [ ] **Step 1: Write failing tests** for `parseCombos`: `null` → `[]`; `"not json"` → `[]`; two entries with the same name → one (the last); entry without `themeId` → dropped; 60 valid entries → 50.
- [ ] **Step 2: Run** `pnpm test` → FAIL.
- [ ] **Step 3: Implement** the module; `initCombos()` called from `App.svelte` `onMount`.
- [ ] **Step 4: Run** `pnpm test` → pass.
- [ ] **Step 5: Commit** `feat: save and apply theme + background presets`.

### Task 5: Settings UI for scenes, presets and effects

**Files:**
- Create: `ui/src/lib/BackgroundSettings.svelte`
- Modify: `ui/src/lib/views/Settings.svelte` (new block `<div id="set-background" class="anchor">` after `set-appearance`), `ui/src/lib/CommandPalette.svelte` (`settings` list: `["background", "Réglages › Arrière-plan : scène, vidéo, préréglages", ["fond", "video", "scene", "wallpaper", "preset", "combinaison"]]`; actions `Arrière-plan : <nom>` for each scene and `Préréglage : <nom>` for each combo), `ui/src/lib/devMock.ts` (`scenes_list` → one image scene, `scene_add`, `scene_set_fallback`, `scene_delete`)

**Interfaces:**
- Consumes: Tasks 1–4 stores and APIs; `open` from `@tauri-apps/plugin-dialog` with filters `Images`/`Vidéos` using the extension lists of the Global Constraints.

UI content (French, exact labels):
- Section title `Arrière-plan`; help line `L'arrière-plan est indépendant du thème : changer l'un ne modifie pas l'autre.`
- Choice grid: `Celui du thème`, the 6 generated presets (`Aucun`, `Aurore`, `Particules`, `Vagues`, `Grille`, `Étoiles`) with a tint colour input, `Fond de <thème>` for each theme whose background is an image or video, each personal scene with a delete button, and `Ajouter une image ou une vidéo…`.
- Personal video scenes show `Image de secours…`.
- Effects: three checkboxes `Vidéos d'arrière-plan`, `Animations`, `Flou des panneaux`, each with a one-line explanation in parentheses (e.g. `Flou des panneaux (rend l'arrière-plan flou derrière les panneaux ; plus joli, mais demande plus à la carte graphique)`), plus `Le profil Économie les désactive tous.` when the profile is eco.
- Presets: list with `Appliquer` / delete, a text input + `Enregistrer la combinaison actuelle`.

- [ ] **Step 1: Build the component** with the labels above; every control keyboard-reachable, `aria-pressed` on the selected scene.
- [ ] **Step 2: Verify in the browser preview** (`pnpm dev`, http://localhost:5173): pick `Étoiles` then switch theme to `Verre` → stars stay; save preset `Soir`, switch both, apply `Soir` → both restored; Ctrl+K `fond` lists the background settings entry.
- [ ] **Step 3: Run** `pnpm check`, `pnpm test` → pass.
- [ ] **Step 4: Commit** `feat: background, presets and effects settings`.

### Task 6: Process measurements (Rust)

**Files:**
- Create: `src-tauri/src/perf.rs`
- Modify: `src-tauri/Cargo.toml` (`sysinfo` — run `cargo search sysinfo` first; 0.40.4 at writing time; `default-features = false`, enable only the process/system feature the docs name), `src-tauri/src/lib.rs`

**Interfaces:**
- Produces: `#[derive(Serialize)] #[serde(rename_all = "camelCase")] struct PerfSample { cpu_percent: f32, memory_mb: f64, processes: usize }`; command `perf_sample() -> PerfSample` (async, `spawn_blocking`); pure `fn tree_totals(procs: &[(u32, Option<u32>, u64, f32)], root: u32) -> (u64, f32, usize)` summing memory bytes and CPU % over `root` and all its descendants. CPU % is normalised to the whole machine (divide by logical CPU count) so 100 % = all cores busy. A `Mutex<sysinfo::System>` kept in a `OnceLock` so successive calls give real CPU deltas (the first call returns 0 % CPU).

- [ ] **Step 1: Write failing test** `tree_totals_counts_descendants_only`: procs `[(1,None,100,5.0),(2,Some(1),50,1.0),(3,Some(2),25,0.5),(9,None,999,50.0)]`, root 1 → `(175, 6.5, 3)`.
- [ ] **Step 2: Run** `cargo test perf` → FAIL.
- [ ] **Step 3: Implement** `tree_totals` and `perf_sample` (root = `std::process::id()`; the WebView2 processes are descendants of the app process).
- [ ] **Step 4: Run** `cargo test perf`, clippy → pass; add `perf_sample` to `devMock.ts` returning `{ cpuPercent: 3.2, memoryMb: 210, processes: 6 }`.
- [ ] **Step 5: Commit** `feat: measure the app's own CPU and memory`.

### Task 7: Measurement overlay

**Files:**
- Create: `ui/src/lib/PerfOverlay.svelte`
- Modify: `ui/src/App.svelte` (render when `ui.perfOpen`), `ui/src/lib/uiState.svelte.ts` (`perfOpen: false`), `ui/src/lib/shortcuts.ts` (Ctrl+Shift+M toggles `ui.perfOpen`), `ui/src/lib/CommandPalette.svelte` (action `Afficher les mesures de performance`), `docs/ARCHITECTURE.md` (one line: perf overlay + `sysinfo` version), `CLAUDE.md` (Commandes: `Ctrl+Maj+M : mesures (CPU, mémoire, images/s) à relever sur la machine de référence`)

**Interfaces:**
- Consumes: `perf_sample` (Task 6), `look`/`effectiveFx` (Task 1).

Content: fixed small panel (tokens only), `role="status"`, lines `Processeur : 3,2 % (toute la machine)`, `Mémoire : 210 Mo (Myvibes et ses 6 processus)`, `Images/s de l'arrière-plan : 30 (cible 30)`, `Profil : Équilibré · effets réduits : 0`. Sample every 2 s; frames counted with `requestAnimationFrame` only while the panel is open; both stop when `document.hidden` (Review Focus 5). No GPU line.

- [ ] **Step 1: Build the component** as described.
- [ ] **Step 2: Verify in the preview**: Ctrl+Shift+M shows the panel with the mock values; hiding the tab and coming back resumes sampling.
- [ ] **Step 3: Manual check in the real app** (`pnpm tauri dev`): with a video scene, minimise the window 10 s, restore → the overlay's CPU reading while minimised is lower than while visible (Review Focus 5). Write the observed values in the commit message body.
- [ ] **Step 4: Full verification:** `cd src-tauri && cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test`; `pnpm check && pnpm test`.
- [ ] **Step 5: Commit** `feat: performance overlay (Ctrl+Shift+M)`, then push, PR to `main`, merge, `powershell -File scripts\release.ps1` (no `-Publish` unless the owner asks).
