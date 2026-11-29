# Phase 2 — Mode immersif 3 zones et paroles v2 — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A full-screen immersive mode with three resizable, hideable zones (library / player + visualizer / synced lyrics) that restores the normal interface on exit, and lyrics matching that cleans titles, scores candidates, lets the user pick or reject a match and shift the timing.

**Architecture:** Lyrics matching stays in `src-tauri/src/lyrics.rs`: pure functions (title cleaning, similarity, scoring, choice store) under unit tests, three async commands on top. The UI extracts the lyrics content into `LyricsView.svelte` (used by the side panel and the immersive right zone) and the seek bar into `SeekBar.svelte` (player bar and immersive centre). The immersive mode is an overlay above the shell (the background layer stays visible behind it); its layout lives in a small store with pure, tested clamping.

**Tech Stack:** Rust (Tauri 2.12, ureq 3, serde), Svelte 5 runes, bits-ui, vitest.

**Spec:** `C:\Users\zBOOK\Downloads\Prompt_global_My_Vibes.txt` §5 (mode immersif, zones, plein écran, restauration) and §11 (recherche et synchronisation des paroles); roadmap `docs/superpowers/plans/2026-11-29-roadmap-univers.md`.

## Global Constraints

- CLAUDE.md applies (tokens only, async commands with `spawn_blocking`, French UI text, keyboard + AA).
- Audio never depends on the UI: entering/leaving the mode, fullscreen or resizing must not send any player command (§5 "Conservation de la lecture audio pendant les changements d'affichage").
- Never claim a search by lyric fragment: LRCLIB is searched by title / artist / album only (§11 "Ne jamais prétendre…").
- Online lookups only when the user enabled LRCLIB (`lyrics.online` = "1"), generic User-Agent `lrclib-client/1.0`, no user identity sent.
- Confidence is shown as a percentage of the score, labelled "correspondance", never as a certainty.
- New commands are added to `ui/src/lib/devMock.ts`.
- Out of scope here (decided): reordering the three zones (§5 says "si cela est techniquement raisonnable"; hide + resize cover the need), and the lyrics font family (§10 typography, phase 4).

## Review Focus

1. Leaving the immersive mode (Esc, button, F11) after the app was already fullscreen keeps it fullscreen; after it was windowed returns to windowed (Task 6 manual check, code in Task 6).
2. A track whose title carries "(Official Video)", "ft. X", "- Remastered 2011" still finds its lyrics; a remix or live version does not silently get the studio lyrics with a high score (tests in Task 1 and Task 2).
3. A user who rejected every candidate ("Aucune ne correspond") never gets lyrics re-fetched automatically for that track (test in Task 3).
4. Zone widths saved on a large screen and restored on a small one never squeeze the centre below 360 px (test in Task 5).
5. The lyrics offset applies to that track only and survives a restart (Task 4 manual check).

---

### Task 1: Title and artist cleaning

**Files:** Modify `src-tauri/src/lyrics.rs` (new pure fns + tests).

**Interfaces:**
- Produces: `pub fn clean_title(s: &str) -> String`, `pub fn clean_artist(s: &str) -> String`.

- [ ] **Step 1: Failing tests** `cleans_titles`:
  - `"Get Lucky (Official Audio) ft. Pharrell Williams"` → `"Get Lucky"`
  - `"Bohemian Rhapsody - Remastered 2011"` → `"Bohemian Rhapsody"`
  - `"Song [Lyrics]"` → `"Song"`; `"Title (feat. X) [Official Video]"` → `"Title"`; `"Hello (Clip officiel)"` → `"Hello"`
  - kept variants: `"Song (Live at Wembley)"` → `"Song (Live at Wembley)"`, `"Song (Remix)"` → `"Song (Remix)"`
  - `cleans_artists`: `"Daft Punk - Topic"` → `"Daft Punk"`, `"Daft Punk feat. Pharrell"` → `"Daft Punk"`, `"AdeleVEVO"` → `"Adele"`
- [ ] **Step 2:** `cd src-tauri && cargo test lyrics` → FAIL.
- [ ] **Step 3: Implement.** Bracketed `(...)`/`[...]` groups are removed when they contain one of: official, officiel, video, vidéo, audio, lyrics, lyric, paroles, clip, visualizer, visualiser, hd, hq, 4k, explicit, remaster, remastered, feat, ft. A trailing ` - <...>` segment is removed when it contains remaster/remastered/version officielle/official. `feat.|ft.|featuring` and everything after are removed (outside brackets too). Whitespace collapsed, trailing `-` trimmed. Artist: strip ` - Topic`, a trailing `VEVO`, and `feat./ft./featuring/&/,/ x ` tails.
- [ ] **Step 4:** tests pass, clippy clean.
- [ ] **Step 5: Commit** `feat: clean video-style titles before looking up lyrics`.

### Task 2: Candidate scoring

**Files:** Modify `src-tauri/src/lyrics.rs`.

**Interfaces:**
- Consumes: `clean_title`, `clean_artist`, `crate::library::scan::fold`.
- Produces: `fn similarity(a: &str, b: &str) -> f32` (Dice coefficient on folded alphanumeric word sets, 0..1); `pub fn score(cand_title: &str, cand_artist: &str, cand_duration: f64, synced: bool, title: &str, artist: &str, duration: f64) -> f32` (0..1).

Formula: `0.45·sim(title) + 0.35·sim(artist) + 0.20·dur`, `dur` = 1 within 2 s, linear down to 0 at 10 s, 0.5 when either duration is unknown (≤ 0). Variant words `live, remix, acoustic, acoustique, instrumental, karaoke, cover, sped up, slowed, nightcore, version` present in one cleaned title and not the other → ×0.6. Synced lyrics → +0.05, capped at 1.

- [ ] **Step 1: Failing tests** `scores_candidates`:
  - exact title, artist, duration, synced → `≥ 0.95`
  - same title, other artist → `< 0.65`
  - wanted `"Song"`, candidate `"Song (Remix)"` → at least `0.3` below the exact match
  - duration 30 s off → lower than the exact match by at least `0.15`
  - accents and case: `"Café"`/`"cafe"` similarity `== 1.0`
- [ ] **Step 2–4:** RED, implement, GREEN + clippy.
- [ ] **Step 5: Commit** `feat: score lyrics candidates (title, artist, duration, variants)`.

### Task 3: Candidates, manual choice and confidence

**Files:** Modify `src-tauri/src/lyrics.rs`, `src-tauri/src/lib.rs` (register commands), `ui/src/lib/devMock.ts`.

**Interfaces:**
- Produces:
  - `Lyrics` gains `#[serde(default)] confidence: Option<f32>` and `#[serde(default)] lrclib_id: Option<i64>` (camelCase `confidence`, `lrclibId`); cache key prefix bumped to `v3`.
  - `#[derive(Serialize)] pub struct Candidate { id: i64, track_name: String, artist_name: String, album_name: String, duration: f64, synced: bool, score: f32 }` (camelCase).
  - `enum Choice { Lrclib(i64), Rejected }` (serde) stored in `data_dir/lyrics/choices.json` (map track key → Choice); pure `fn load_choice_in(dir: &Path, key: &str) -> Option<Choice>`, `fn save_choice_in(dir: &Path, key: &str, c: Option<Choice>) -> Result<(), String>` (`None` forgets the choice). Track key = existing cache key text without the `v3` prefix.
  - Commands: `lyrics_candidates(artist, title, album, duration) -> Vec<Candidate>` (LRCLIB `/api/search` with cleaned artist + title; if empty, again with `track_name` only; scored, sorted desc, max 15); `lyrics_choose(artist, title, duration, id: Option<i64>) -> Option<Lyrics>` (`Some(id)` saves `Lrclib(id)` and returns `/api/get/{id}`; `None` saves `Rejected`, returns `None`); `lyrics_get` unchanged signature: local first; then a saved `Rejected` → `None`, saved `Lrclib(id)` → that record (confidence `1.0`); else exact `/api/get` with cleaned names (confidence = its score), else best search candidate if its score `≥ 0.70`, else `None`.
- [ ] **Step 1: Failing tests:** `choices_round_trip` (save `Lrclib(42)`, load → same; save `None`, load → `None`); `rejected_choice_is_kept` (save `Rejected`, load → `Rejected`) — Review Focus 3; `candidates_are_ranked` on a pure `fn rank(list: Vec<LrcLib>, title, artist, duration) -> Vec<Candidate>` (three records, best first, max 15).
- [ ] **Step 2–4:** RED, implement (`LrcLib` gains `id: i64`, `track_name`, `artist_name`, `album_name` with `#[serde(default)]`), GREEN + clippy. Mock: `lyrics_candidates` → three candidates, `lyrics_choose` → the mock lyrics.
- [ ] **Step 5: Commit** `feat: pick, reject and rank lyrics matches`.

### Task 4: Lyrics view v2 (shared component)

**Files:** Create `ui/src/lib/LyricsView.svelte`, `ui/src/lib/lyricsOffset.ts` + `ui/src/lib/lyricsOffset.test.ts`; Modify `ui/src/lib/LyricsPanel.svelte` (header + `<LyricsView />` only).

**Interfaces:**
- Consumes: commands of Task 3; `ps`, `player`.
- Produces: `<LyricsView size?: "s" | "m" | "l" />` (no own header); `offsetKey(artist: string, title: string): string` (`lyrics.offset.` + lowercase `artist|title`), `activeLine(times: number[], position: number, offset: number, lead = 0.15): number` (index of the last line with `t + offset <= position + lead`, −1 before the first).

UI content (exact French): source line `Source : LRCLIB · correspondance 92 %` (no percentage for local files); button `Pas les bonnes paroles ?` opening a `Modal` titled `Choisir les paroles` listing candidates as `Titre — Artiste · Album · 3:44 · synchronisées|texte seul · 87 %`, plus `Aucune ne correspond` and the note `La recherche se fait par titre, artiste et album : LRCLIB ne permet pas de chercher par extrait de paroles.`; offset control `Décalage : +0,3 s` with buttons `−0,1 s`, `+0,1 s`, `Réinitialiser` (range ±10 s, persisted per track with `offsetKey`); size buttons `A−` / `A+` cycling s/m/l (setting `lyrics.size`).
- [ ] **Step 1: Failing tests** for `activeLine`: times `[0, 4, 8]`, position 4.0, offset 0 → `1`; position 3.9 → `1` (lead 0.15); offset `+1` at position 4.0 → `0`; position −1 → `−1`. `offsetKey("Kiro", "Néons")` → `"lyrics.offset.kiro|néons"`.
- [ ] **Step 2–4:** RED, implement, GREEN; `pnpm check`.
- [ ] **Step 5: Preview check** (`pnpm dev`): candidates modal lists three items, choosing one replaces the lyrics; `+0,1 s` ×3 shows `+0,3 s` and the highlighted line moves later; reload keeps `+0,3 s` (Review Focus 5).
- [ ] **Step 6: Commit** `feat: lyrics view with match choice, offset and size`.

### Task 5: Immersive layout store

**Files:** Create `ui/src/lib/immersive.svelte.ts`, `ui/src/lib/immersive.test.ts`.

**Interfaces:**
- Produces: `type ZoneLayout = { left: { visible: boolean; width: number }; right: { visible: boolean; width: number } }`; `DEFAULT_LAYOUT` (both visible, left 320, right 380); `clampLayout(l: ZoneLayout, total: number): ZoneLayout` (each side 220–560 px; when both visible sides leave the centre under 360 px, shrink the larger side first, then the other, never below 220; a side that still does not fit is hidden); `parseLayout(raw: string | null): ZoneLayout` (invalid → default); store `imm = { open: boolean; layout: ZoneLayout; wasFullscreen: boolean }`; `openImmersive()`, `closeImmersive()`, `toggleZone(z: "left" | "right")`, `setWidth(z, px)`, `resetLayout()`; setting `immersive.layout`.
- [ ] **Step 1: Failing tests:** default layout at 1600 px unchanged; left 560 + right 560 at 1280 px → centre ≥ 360 (Review Focus 4); 900 px total → one side hidden, centre ≥ 360; width 100 → 220; `parseLayout("x")` → default.
- [ ] **Step 2–4:** RED, implement, GREEN.
- [ ] **Step 5: Commit** `feat: immersive layout store with safe zone widths`.

### Task 6: Immersive mode

**Files:** Create `ui/src/lib/Immersive.svelte`, `ui/src/lib/SeekBar.svelte` (seek logic moved out of `PlayerBar.svelte`, including the hold-until-confirmed target); Modify `ui/src/lib/PlayerBar.svelte` (use `SeekBar`, add button `Mode immersif` with `Maximize2`), `ui/src/App.svelte` (render `<Immersive />` when `imm.open`), `ui/src/lib/shortcuts.ts` (F11 toggles), `ui/src/lib/CommandPalette.svelte` (action `Mode immersif (F11)`), `src-tauri/capabilities/default.json` (`core:window:allow-set-fullscreen`, `core:window:allow-is-fullscreen`), `CLAUDE.md` / `docs/ARCHITECTURE.md` (one line each).

**Interfaces:**
- Consumes: Task 5 store, `LyricsView`, `Visualizer`, `QueuePanel` list content, `TrackList`, `lib.tracks`, `Cover`, `quality`.

Content:
- Top bar (auto-dims after 3 s without pointer movement, always reachable with Tab): `Bibliothèque` / `Paroles` toggles (aria-pressed), `Disposition par défaut`, `Plein écran` toggle, `Quitter (Échap)`.
- Left zone tabs `File d'attente` | `Bibliothèque` (search box + `TrackList` of `lib.tracks({ query })`, 300 ms debounce).
- Centre: cover (up to 320 px), title, artist, album and quality line, prev / play-pause / next, `SeekBar`, volume, `Visualizer` (fills remaining height).
- Right zone: `LyricsView size="l"`.
- Splitters: `role="separator"`, `aria-orientation="vertical"`, `aria-valuenow` = width, pointer drag and ←/→ (16 px), persisted through `setWidth`; widths re-clamped on window resize.
- Open: remember `isFullscreen()` in `imm.wasFullscreen`, then `setFullscreen(true)`. Close (Esc when no modal is open, button, F11): `setFullscreen(imm.wasFullscreen)`. No player command is sent (Global Constraints).
- Panels: `--surface` with `backdrop-filter: blur(var(--blur))`, `--radius-l`, `--shadow`; respects `no-blur`.

- [ ] **Step 1: Build** `SeekBar` and switch `PlayerBar` to it; `pnpm check` + preview: seek still works and keyboard arrows still add up (regression of phase 1 fixes).
- [ ] **Step 2: Build** `Immersive.svelte` and wiring.
- [ ] **Step 3: Preview check:** F11 opens; hide `Bibliothèque` then `Disposition par défaut` brings it back; ←/→ on a splitter changes the width; Esc closes and the previous view is shown unchanged; playback position keeps advancing throughout.
- [ ] **Step 4: Manual check in the real app** (owner): enter/leave from windowed and from fullscreen (Review Focus 1).
- [ ] **Step 5: Full verification** (`cargo fmt --check`, clippy, `cargo test`, `pnpm check`, `pnpm test`), commit `feat: immersive three-zone mode (F11)`, final review, fixes, push, PR, merge, `scripts\release.ps1`.
