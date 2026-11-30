# Phase 5 — Bibliothèque de scènes : Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A scene library for the background layer: a bundled catalogue of verified free videos downloaded on demand, an optional Pixabay search with the user's own key, source and licence shown everywhere, and a background made from the current cover.

**Architecture:** The catalogue is a JSON file compiled into the app (`src-tauri/src/scene_catalog.json`, built on 2026-11-30 from Wikimedia Commons: licence, author and file checked one by one) with its posters shipped in `ui/public/scenes`. Downloads run in Rust (async command, host allow-list, size cap, progress events) into the existing `data_dir/scenes/<id>/` folders, with a `credit` block in `scene.json`. The UI never sends a URL: it sends an id that Rust resolves in its own catalogue or in the search results it remembered.

**Tech Stack:** Rust (`ureq` 3, existing `scenes` module and `downloads::tools::fetch`), Svelte 5, vitest.

**Spec:** `C:\Users\zBOOK\Downloads\Prompt_global_My_Vibes.txt` §4, §18 (licences) ; `docs/superpowers/plans/2026-11-29-roadmap-univers.md` (phase 5) ; `CLAUDE.md`.

## Global Constraints

- Licences and platform terms are respected (prompt §4, CLAUDE.md rule 6): no scraping, no account, no cookie. **Pexels is not integrated**: its API guidelines forbid « making Pexels content available as a wallpaper app ». Mixkit has no API and forbids redistribution: not integrated. Pixabay: user's own key, results cached 24 h, « Vidéos fournies par Pixabay » shown with every result list, author and page link on each result.
- Nothing is downloaded at first launch; a video is fetched only when the user asks for it.
- Downloads: HTTPS only, hosts `upload.wikimedia.org`, `thumb.wikimedia.org`, `cdn.pixabay.com`; 64 MB at most; `webm` or `mp4` only; written into Myvibes' own data folder.
- The API key is stored in the local settings database, sent only to `pixabay.com`, never logged, never returned to the UI in full.
- Network and disk work in async commands (rule 2); the audio thread is not involved.
- Styles through tokens; keyboard, focus, AA; French UI text; no performance figure announced.
- A video that cannot play falls back to its poster (existing `fallback` mechanism).

## Review Focus

1. A download interrupted (network cut, app closed): no half-written scene listed, no leftover blocking a retry.
2. A URL outside the allow-list reaching the downloader (tampered cache, redirect): refused.
3. A Pixabay answer with missing renditions, empty URLs, zero sizes or unexpected types: skipped, no panic.
4. No key, wrong key, quota exceeded, offline: a clear French message, the catalogue keeps working.
5. Deleting a downloaded scene that is the current background: back to the theme's background, files removed, the catalogue offers it again.

---

### Task 1: Catalogue and credited downloads (Rust)

**Files:** Modify `src-tauri/src/scenes.rs`, `src-tauri/src/downloads/tools.rs` (`fetch` becomes `pub(crate)` with a byte limit), `src-tauri/src/lib.rs`, `src-tauri/tauri.conf.json` (nothing for the catalogue: posters are local). Create `docs/SCENES_LICENCES.md`.

**Interfaces — Produces:**
- `Credit { source, author, license, license_url, page_url }` (camelCase) and `Scene.credit: Option<Credit>`, `Scene.remote_id: Option<String>` (both read from `scene.json`).
- `RemoteScene { id, name, category: Option<String>, author, license, license_url, page_url, video_url, poster_url, height, size, duration, source }` — `id` is `commons:<slug>` or `pixabay:<n>`; `video_url` is never serialized to the UI (`#[serde(skip_serializing)]`).
- `catalog() -> Vec<RemoteScene>` (parsed once from `include_str!("scene_catalog.json")`).
- `allowed_url(url: &str) -> bool` — `https://`, host exactly one of the three allowed, no credentials, no port.
- `install_remote(dir: &Path, r: &RemoteScene, fetch: &dyn Fn(&str, &Path) -> Result<(), String>) -> Result<Scene, String>` — refuses a URL outside the allow-list or an extension other than webm/mp4; downloads into `<dir>/.tmp-<id>/` then renames to the final folder (`commons-<slug>` / `pixabay-<n>`), so an interrupted download leaves nothing listed; poster saved as `fallback.jpg` when it can be fetched (its failure is not an error); writes `scene.json` with name, credit and remoteId; an already installed scene is returned as is.
- Commands: `scenes_catalog() -> Vec<RemoteScene>`, `scene_download(id: String) -> Scene` (looks the id up in the catalogue or in the remembered search hits; emits `scenes://progress` `{ id, done, total }`).
- `tools::fetch(url, dest, max_bytes: Option<u64>, progress)`: stops with an error when the announced or received size exceeds the limit.

- [ ] **Step 1: failing tests** in `scenes.rs`: `catalog_is_valid` (≥ 10 entries, unique ids starting with `commons:`, every `video_url` and `poster_url` passes `allowed_url`, licence and author non-empty, size ≤ 64 MB); `allow_list` (accepts the three hosts; refuses `http://`, `https://evil.example/x.webm`, `https://upload.wikimedia.org.evil.example/x`, `https://user@upload.wikimedia.org/x`, `https://upload.wikimedia.org:8080/x`); `install_remote_writes_scene_and_credit` (fake fetch writing bytes: scene listed with kind `video`, credit and remoteId read back, fallback present); `interrupted_download_leaves_nothing` (fake fetch failing on the video: error, `list_in` empty, no folder left, a retry with a working fetch succeeds); `refuses_urls_outside_the_allow_list` (fetch never called).
- [ ] **Step 2:** `cargo test --lib scenes` → FAIL.
- [ ] **Step 3:** implement; `docs/SCENES_LICENCES.md` lists the catalogue (name, author, licence, page).
- [ ] **Step 4:** `cargo test --lib`, clippy → PASS.
- [ ] **Step 5:** commit `feat: verified scene catalogue with credited downloads`.

### Task 2: Pixabay search (Rust)

**Files:** Create `src-tauri/src/scene_search.rs`. Modify `src-tauri/src/lib.rs`, `src-tauri/tauri.conf.json` (CSP `img-src` gains `https://cdn.pixabay.com` for result thumbnails).

**Interfaces — Consumes:** `RemoteScene`, `allowed_url`. **Produces:** `parse_pixabay(v: &serde_json::Value) -> Vec<RemoteScene>` (per hit: the `medium` rendition, or `small` when medium is missing, empty, over 64 MB or not allowed; name = the first three tags; author = `user`; page = `pageURL`; licence « Licence de contenu Pixabay », `https://pixabay.com/service/license-summary/`; hits with no usable rendition skipped); `cache_file(dir, query, page)` and `fresh(path, now) -> bool` (24 h); command `scene_search(query: String, page: u32) -> SearchResult { scenes, total, cached }` (key from setting `scenes.pixabayKey`; `safesearch=true`, `per_page=24`, `min_width=1280`; French errors for no key, HTTP 400/401 (key refused), 429 (quota), network); the hits are remembered so `scene_download` can resolve their ids. Command `scene_key_status() -> { set: bool, hint: String }` (last four characters only).

- [ ] **Step 1: failing tests**: `parses_the_documented_answer` (the example of the Pixabay documentation: one scene, id `pixabay:125`, 1280×720 medium URL, poster, author `Coverr-Free-Footage`, duration 12); `skips_unusable_hits` (medium empty and small on another host → skipped; medium of 200 MB → small taken; hit without `videos` → skipped; `hits` not an array → empty); `cache_is_fresh_for_a_day`.
- [ ] **Step 2:** `cargo test --lib scene_search` → FAIL.
- [ ] **Step 3:** implement.
- [ ] **Step 4:** `cargo test --lib`, clippy → PASS.
- [ ] **Step 5:** commit `feat: Pixabay scene search with the user's key`.

### Task 3: Scene library in the settings

**Files:** Create `ui/src/lib/sceneLib.ts`, `ui/src/lib/sceneLib.test.ts`, `ui/src/lib/SceneLibrary.svelte`. Modify `ui/src/lib/scene.svelte.ts`, `ui/src/lib/BackgroundSettings.svelte`, `ui/src/lib/devMock.ts`, `ui/src/lib/CommandPalette.svelte`.

**Interfaces — Produces:** `sceneLib.ts`: `CATEGORIES` (the 17 of prompt §4: id, French label, English search words for Pixabay), `creditLine(c: Credit): string` (« Wikimedia Commons · BLM Oregon & Washington · Domaine public »), `licenseLabel(l)` (« Public domain » → « Domaine public »), `sizeLine(r)` (« 1080p · 12 s · 15,6 Mo », parts omitted when unknown), `inCategory(scenes, id)`. `scene.svelte.ts`: `Scene.credit`, `Scene.remoteId`, `RemoteScene`, `scenesApi.catalog/search/download/keyStatus`.

- [ ] **Step 1: failing tests** `sceneLib.test.ts`: 17 categories with unique ids, labels and search words; `creditLine` with and without author; `licenseLabel`; `sizeLine` with missing size/duration; `inCategory`.
- [ ] **Step 2:** `pnpm test sceneLib` → FAIL.
- [ ] **Step 3:** implement `SceneLibrary.svelte` (rendered in Réglages › Arrière-plan): category buttons, catalogue cards (poster, name, credit, size line, « Télécharger » with progress, then « Utiliser » / « Supprimer »), sentence when a category has no verified scene, Pixabay block (key field with show/clear, where to get a key, search box, results with « Vidéos fournies par Pixabay », pagination « Plus de résultats »), errors in French. Local scenes in `BackgroundSettings` show their credit line. Dev mock answers the new commands.
- [ ] **Step 4:** `pnpm test`, `pnpm check`, detector → PASS; preview check.
- [ ] **Step 5:** commit `feat: scene library with licences`.

### Task 4: Background from the current cover

**Files:** Modify `ui/src/lib/scene.svelte.ts` (+ test), `ui/src/lib/Background.svelte`, `ui/src/lib/BackgroundSettings.svelte`.

**Interfaces:** `SceneChoice` gains `{ kind: "cover" }`; `coverBackdrop(choice, coverPath): string | null` (the cover path when the choice is `cover` and a cover exists; otherwise null → the theme's background is used).

- [ ] **Step 1: failing test** in `scene.test.ts`: `coverBackdrop` for the three cases; `initScene` accepts the saved kind `cover`.
- [ ] **Step 2:** `pnpm test scene` → FAIL.
- [ ] **Step 3:** implement: the cover is drawn into a 24×24 canvas stretched over the window (the browser's own smoothing gives the soft colours, no blur filter to pay at each frame); option « Pochette du titre en cours » in the background choices.
- [ ] **Step 4:** `pnpm test`, `pnpm check` → PASS; preview check.
- [ ] **Step 5:** docs (CLAUDE.md, ARCHITECTURE.md, roadmap) and commit `feat: background from the current cover`.
