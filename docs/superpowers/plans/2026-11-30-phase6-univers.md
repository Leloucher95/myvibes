# Phase 6 — Les univers : Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A theme becomes a whole look: besides its colours it picks, from closed lists, a panel material, a player bar, a mini-player, a visualizer, a home layout, an immersive layout and a matching scene category. The eleven themes of the prompt (plus the existing « Verre ») each get their own combination.

**Architecture:** `theme.json` gains an optional `look` object. Rust validates every key and value against a whitelist (`themes::LOOK`): a theme still carries no CSS and no script. The UI turns the look into `data-*` attributes on `<html>`; a stylesheet of *materials* and a few component variants react to them, built only from design tokens. Layout and visualizer suggestions never overwrite what the user chose: they apply while the user has made no choice, or when the user asks for them.

**Tech Stack:** Rust (`themes.rs`), Svelte 5, CSS custom properties, vitest.

**Spec:** `C:\Users\zBOOK\Downloads\Prompt_global_My_Vibes.txt` §2, §6, §7 ; roadmap phase 6 ; `CLAUDE.md` rules 3, 4, 8.

## Global Constraints

- Themes are data (rule 3): `look` holds only whitelisted words; unknown keys or values are rejected in Rust and ignored in the UI.
- Styles through tokens only (rule 4): materials redefine derived tokens (`--edge`, `--panel-overlay`), variants use existing tokens.
- A theme change never resets the user's background, typography, saved layouts or chosen visualizer (prompt §3).
- Readability first (prompt §5): no material may lower text contrast; decorative overlays stay under 6 % opacity.
- The mini-player follows the active theme (prompt §7) and keeps its essential controls.
- Must stay fluid on the HP 250 G7: static gradients and shadows only, no new animation loop, no figure announced.
- French UI text; keyboard and focus unchanged.

## Review Focus

1. A user who already chose a visualizer style, a home layout or immersive widths: switching theme must not change them.
2. A theme file with an unknown `look` key or value (imported theme, older app): rejected on import in Rust; a stored one is ignored in the UI without breaking the theme.
3. Switching from a theme with a look to one without: no leftover attribute or style.
4. The mini-player window opened before a theme change: it follows the change.
5. Every material on every bundled palette: text and controls stay readable (AA), including menus, dialogs and toasts.

---

### Task 1: `look` in the theme schema (Rust) and the twelve theme files

**Files:** Modify `src-tauri/src/themes.rs`, `themes/*/theme.json`. Create `themes/vert/theme.json`.

**Interfaces — Produces:** `Theme.look: BTreeMap<String, String>` (serde default, omitted when empty); `LOOK: &[(&str, &[&str])]`:
`material` flat|glass|holo|neon|paper|analog|oled · `player` bar|floating|deck · `mini` clean|glass|holo|modular|analog|dark · `visualizer` bars|wave|circle|spectrum|vu|particles|holo|minimal · `layout` equilibre|lecteur|bibliotheque|minimal · `immersive` three|player-lyrics|player-only|library-player · `scene` the 17 category ids of `sceneLib.ts`.

- [ ] **Step 1: failing tests**: `accepts_a_whitelisted_look`; `rejects_unknown_look_keys_and_values` (`material: "lava"`, `script: "x"`, `player: "bar; }"`); `bundled_themes_define_a_universe` (every bundled theme has the seven keys, and `vert` exists).
- [ ] **Step 2:** `cargo test --lib themes` → FAIL.
- [ ] **Step 3:** implement; write the looks; add « Vert (style Apple) » (the prompt's eleventh theme; « Verre » stays as a twelfth); Nature becomes translucent as §6 asks.
- [ ] **Step 4:** `cargo test --lib`, clippy → PASS.
- [ ] **Step 5:** commit `feat: themes pick a look from whitelisted choices`.

### Task 2: Applying the look

**Files:** Create `ui/src/lib/universe.ts`, `ui/src/lib/universe.test.ts`, `ui/src/lib/tokens/materials.css`. Modify `ui/src/lib/appearance.svelte.ts`, `ui/src/lib/tokens/tokens.css`, `ui/src/app.css` or `ui/src/main.ts` (import), panels (`App.svelte`, `QueuePanel`, `LyricsPanel`, `ImmersiveMode`, `views/Home.svelte`), `PlayerBar.svelte`, `MiniPlayer.svelte`, `Mini.svelte`, `viz/settings.ts` (+ test), `Visualizer.svelte`, `VisualizerSettings.svelte`, `immersive.svelte.ts`, `layout.svelte.ts`, `AppearanceSettings.svelte`, `SceneLibrary.svelte`, `typo.svelte.ts`, `devMock.ts`.

**Interfaces — Produces:** `universe.ts`: `Look { material, player, mini, visualizer: VizStyle | null, layout: string | null, immersive, scene: string | null }`; `resolveLook(raw: Record<string, string> | undefined): Look` (defaults flat / bar / clean / null / null / three / null; an unknown value falls back to its default); `applyLook(l, el)` (sets `data-material`, `data-player`, `data-mini`; removes them when they are the defaults); `LAYOUT_NAMES` (id → name of an existing home preset); `immersiveLayout(kind): ZoneLayout`. `appearance.svelte.ts`: `currentLook()`. `viz/settings.ts`: `VizSettings.followTheme` (true when nothing was saved, false for settings saved before this field existed) and `shownStyle(s, themeStyle)`.

- [ ] **Step 1: failing tests** `universe.test.ts`: `resolveLook` defaults and unknown values; `applyLook` on a fake element (sets, then removes on defaults); every `LAYOUT_NAMES` value is a preset name of `layout.svelte.ts`; `immersiveLayout` for the four kinds (three: both sides; player-lyrics: left hidden; player-only: both hidden; library-player: right hidden). `viz/settings.test.ts`: `parseViz(null).followTheme` true, `parseViz('{"style":"vu"}').followTheme` false, explicit value kept; `shownStyle` follows the theme only when asked and when the theme names a style.
- [ ] **Step 2:** `pnpm test universe settings` → FAIL.
- [ ] **Step 3:** implement: materials stylesheet; `background-image: var(--panel-overlay)` on panels; player bar and mini-player variants; the mini window loads the theme, the look and the typography and reloads them on `appearance://changed`; visualizer style « Celui du thème »; immersive « Disposition par défaut » uses the theme's layout, as does a first opening; home layout follows the theme until the user picks one; « Adopter la disposition et le visualiseur de ce thème » in the appearance settings; the scene library names the category that matches the theme.
- [ ] **Step 4:** `pnpm test`, `pnpm check`, detector → PASS; preview check of each material.
- [ ] **Step 5:** docs (CLAUDE.md, ARCHITECTURE.md, roadmap) and commit `feat: universes applied to panels, player, mini-player and visualizer`.
