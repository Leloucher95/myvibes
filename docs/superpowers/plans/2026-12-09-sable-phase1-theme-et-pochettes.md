# Sable, phase S1 — thème, défaut et pochettes génératives : Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Sable existe comme univers et comme thème livré, devient le thème d'une installation neuve, et chaque pochette absente est remplacée par une pochette générée, stable pour un même album.

**Architecture:** Un 14ᵉ univers `sable` dans la liste blanche `themes::LOOK` (miroir `universe.ts`) et un thème `themes/sable/theme.json` (jetons seulement). Les pochettes génératives sont calculées en TypeScript pur (`genCover.ts` : graine → composition + deux couleurs d'une palette de 6 jetons `--art-*`) et dessinées en CSS (`tokens/gencover.css`) ; `Cover.svelte` les affiche quand l'image manque et que le réglage `covers.generated` est actif.

**Tech Stack:** Rust (`themes.rs`), Svelte 5, CSS custom properties, vitest, `@fontsource-variable/manrope` 5.3.2 (OFL-1.1).

**Spec:** `docs/superpowers/plans/2026-12-09-roadmap-sable.md` ; canevas « Myvibes · écrans », page Sable (`docs/product/screens/project/Sable-*.dc.html`) ; `.impeccable/surfaces/ui-src-app-svelte.md` ; `CLAUDE.md` règles 3, 4, 8.

## Global Constraints

- Thèmes = données (règle 3) : `theme.json` ne contient que des jetons de `TOKENS` et des mots de `LOOK`.
- Style uniquement via les jetons (règle 4) : les couleurs des pochettes sont les jetons `--art-1` … `--art-6`, jamais en dur dans un composant.
- Palette Sable : fond `#121212`, surface `#1A1918`, texte `#EDEBE6`, texte secondaire `#B8B5AF`, accent `#D4B48C` (réservé à ce qui joue). Art : `#B5573A`, `#24434E`, `#E6E0D4`, `#C9A13B`, `#5B4E6E`, `#3E5A3B`.
- Police : Manrope (400, 500, 600) livrée avec l'app via `@fontsource-variable/manrope` 5.3.2 ; repli `Segoe UI Variable Text, Segoe UI, sans-serif`.
- Contraste AA de tout texte (règle 8) ; les pochettes générées sont décoratives (`aria-hidden`, aucune information que le titre ne donne pas déjà).
- Une pochette générée n'est jamais écrite sur disque ni en base.
- Thème par défaut = `sable` quand `theme.active` est absent ; un thème choisi n'est jamais remplacé.
- Fluide sur le HP 250 G7 : dégradés CSS statiques, aucune animation, aucun canvas ; aucun chiffre annoncé.
- Textes de l'interface en français, au vouvoiement comme le reste de l'app.

## Review Focus

1. Une pochette qui existe en base mais dont le fichier a disparu (`onerror`) : la pochette générée prend sa place, pas l'icône. → Task 4, étape de vérification (une pochette fictive au chemin invalide dans `devMock.ts`).
2. Des titres sans lettre, vides, en emoji, en écriture non latine ou d'un seul mot très long : jamais de pochette « mot » vide ou débordante. → tests Task 3.
3. Les morceaux d'« Album inconnu » / « Artiste inconnu » : pas tous la même pochette (graine = titre). → test Task 3.
4. Réglage désactivé : l'icône revient partout, y compris dans la fenêtre du mini-lecteur (fenêtre à part). → Task 4, étape de vérification.
5. Un utilisateur qui n'a jamais choisi de thème passe à Sable à la mise à jour ; celui qui en a choisi un le garde. → test Task 2.

---

### Task 1: Univers `sable` et thème livré

**Files:**
- Modify: `src-tauri/src/themes.rs` (`LOOK` universe, tests `bundled_themes_are_valid` 12 → 13)
- Create: `themes/sable/theme.json`
- Modify: `ui/src/lib/universe.ts` (`UNIVERSES`, `UNIVERSE_LABEL.sable = "Sable"`), `ui/src/lib/universe.test.ts` (13 thèmes livrés)
- Modify: `ui/src/lib/tokens/universes.css` (bloc `[data-universe="sable"]`)
- Modify: `package.json`, `ui/src/main.ts` (import `@fontsource-variable/manrope`)
- Modify: `docs/ARCHITECTURE.md` (univers sable, police livrée et sa licence OFL)

**Interfaces:**
- Produces: id d'univers `"sable"` ; id de thème `"sable"` ; famille de police `"Manrope Variable"`.

- [ ] **Step 1: Tests rouges.** Rust : `bundled_themes_are_valid` attend 13 thèmes ; nouveau `sable_is_the_matte_default_look` : le thème `sable` a `universe: sable`, `material: flat`, `visualizer: wave`, `immersive: player-lyrics`, `c-accent: #D4B48C`. UI : `universe.test.ts` attend 13 thèmes livrés et un `UNIVERSE_LABEL` pour `sable`.
- [ ] **Step 2:** `cd src-tauri && cargo test --lib themes` puis `pnpm test universe` → FAIL (thème et univers absents).
- [ ] **Step 3: Implémenter.** `theme.json` : `id "sable"`, `name "Sable"`, jetons de la palette ci-dessus (`c-surface-2 #232120`, `c-border #2E2C29`, `c-accent-text #121212`, `c-focus #D4B48C`, `radius-s/m/l` 6/10/16 px, `font-ui` et `font-display` `"Manrope Variable, Segoe UI Variable Text, Segoe UI, sans-serif"`, `surface-opacity 1`, `glass 0`), `background { type: generated, src: none }`, `look` : universe sable, material flat, player bar, mini clean, visualizer wave, layout equilibre, immersive player-lyrics, scene abstrait (les valeurs `column` et `pastille` arrivent en S3 et S4). Bloc `universes.css` : partir du bloc le plus proche (`cinema`) et reprendre la planche `Sable-immersif` (pochette à gauche, paroles au centre, commandes en bas), longueurs en multiples de `--u`. `npm view @fontsource-variable/manrope version` avant `pnpm add`.
- [ ] **Step 4:** `cargo test --lib`, `cargo clippy --all-targets -- -D warnings`, `pnpm test`, `pnpm check` → PASS (le test AA de `appearance.test.ts` couvre Sable d'office).
- [ ] **Step 5:** commit `feat(themes): the Sable universe and theme`.

### Task 2: Sable, thème d'une installation neuve

**Files:**
- Modify: `ui/src/lib/appearance.svelte.ts` (constante, ligne 240), `ui/src/lib/AppearanceSettings.svelte` (ligne 196), `ui/src/lib/universe.test.ts` (test « fresh install », ligne 19)

**Interfaces:**
- Produces: `export const DEFAULT_THEME = "sable"` dans `appearance.svelte.ts`, seule source du thème par défaut (remplace les deux `"live-wallpaper"` écrits en dur).

- [ ] **Step 1: Test rouge.** `universe.test.ts` : `DEFAULT_THEME` est un thème livré ; son look résout `universe sable`, `layout equilibre`, `immersive player-lyrics`, `visualizer wave` (remplace l'attente sur `live-wallpaper`).
- [ ] **Step 2:** `pnpm test universe` → FAIL (`DEFAULT_THEME` absent).
- [ ] **Step 3:** déclarer `DEFAULT_THEME`, l'utiliser à l'ouverture (`getSetting("theme.active") ?? DEFAULT_THEME`) et à la suppression du thème actif.
- [ ] **Step 4:** `pnpm test`, `pnpm check` → PASS.
- [ ] **Step 5:** commit `feat(themes): Sable is the default theme of a new install`.

### Task 3: Pochettes génératives — le calcul

**Files:**
- Create: `ui/src/lib/genCover.ts`, `ui/src/lib/genCover.test.ts`

**Interfaces:**
- Produces:
  - `type GenKind = "arcs" | "horizon" | "moon" | "word" | "band" | "aurora" | "sun" | "fog" | "rings" | "tide" | "dune"` (les 11 compositions du canevas)
  - `interface GenCover { kind: GenKind; a: number; b: number; word: string }` — `a`, `b` : indices 1..6 des jetons `--art-*`, `a !== b` ; `word` vide sauf pour `"word"`.
  - `coverSeed(t: { title: string; artist: string; album: string }): string` — album connu (non vide, différent de `"Album inconnu"`) : `artiste|album` repliés (casse et accents) ; sinon `artiste|titre`.
  - `genCover(seed: string, title: string): GenCover` — FNV-1a 32 bits sur la graine ; `word` = premier mot du titre d'au moins 2 lettres, en minuscules, 6 caractères au plus ; aucun mot possible → la composition `"word"` devient `"rings"`.
- Réutilise le repli d'accents de `settingsNav.ts` (`plain`, ligne 62) : l'exporter plutôt que le réécrire.

- [ ] **Step 1: Tests rouges** (`genCover.test.ts`) :
  - `same seed, same cover` : `genCover(s, t)` deux fois → égal.
  - `an album shares one cover` : deux titres de `{ artist: "Atelier Nord", album: "Marée basse" }` → même `coverSeed`.
  - `unknown albums do not all look alike` : `{ album: "Album inconnu" }` avec deux titres → graines différentes.
  - `every composition shows up` : sur 2 000 graines `seed-${i}`, les 11 `kind` apparaissent.
  - `the word is short and never empty` : pour `"Sel"`, `"   "`, `"123 — !!!"`, `"🎵🎵"`, `"東京の夜"`, `"Supercalifragilistique"` : si `kind === "word"` alors `1 < word.length <= 6` ; `"123 — !!!"` et `"🎵🎵"` ne donnent jamais `"word"`.
  - `two different colours` : `a !== b`, tous deux dans 1..6.
- [ ] **Step 2:** `pnpm test genCover` → FAIL (module absent).
- [ ] **Step 3:** implémenter `coverSeed` et `genCover` dans `genCover.ts` (aucune dépendance au DOM).
- [ ] **Step 4:** `pnpm test genCover` → PASS.
- [ ] **Step 5:** commit `feat(covers): deterministic generated covers`.

### Task 4: Pochettes génératives — rendu, réglage, appelants

**Files:**
- Create: `ui/src/lib/GenCover.svelte`, `ui/src/lib/tokens/gencover.css`
- Modify: `ui/src/lib/tokens/tokens.css` (`--art-1..6` par défaut), `ui/src/lib/tokens/universes.css` (bloc sable : la palette art ci-dessus), `ui/src/main.ts` (import CSS)
- Modify: `ui/src/lib/Cover.svelte` (props `seed?: string; title?: string`)
- Modify: `ui/src/lib/appearance.svelte.ts` (réglage), `ui/src/lib/AppearanceSettings.svelte` (interrupteur `id="gen-covers"`), `ui/src/lib/settingsNav.ts` (`ENTRIES`)
- Modify: les 21 appelants de `<Cover` (`rg "<Cover" ui/src`) qui ont un morceau ou un `QueueItem` sous la main
- Modify: `CLAUDE.md`, `docs/ARCHITECTURE.md`, la feuille de route (S1 faite)

**Interfaces:**
- Consumes: `genCover`, `coverSeed` (Task 3).
- Produces:
  - `<GenCover seed title />` : un élément `aria-hidden="true"` aux classes `gc gc-<kind>`, couleurs `var(--art-a)`/`var(--art-b)` posées en ligne à partir de `a`, `b` ; le mot (`"word"`) dimensionné en `cqw`.
  - `appearance.svelte.ts` : `look.genCovers: boolean` (réglage `covers.generated`, absent = activé), `setGenCovers(on: boolean): Promise<void>`, `parseGenCovers(raw: string | null): boolean`.
  - `Cover.svelte` : sans image (ou image en erreur), avec `seed` et `look.genCovers` → `<GenCover>` ; sinon l'icône actuelle.
  - `ENTRIES` : `control("appearance", "Pochettes générées pour les morceaux sans image", ["pochette", "cover", "image", "generee", "absente"], "gen-covers")`.

- [ ] **Step 1: Tests rouges.** `appearance.test.ts` : `parseGenCovers(null) === true`, `parseGenCovers("0") === false`, `parseGenCovers("1") === true`. Le test existant de `settingsNav.test.ts` échoue tant que `id="gen-covers"` n'est pas écrit dans `AppearanceSettings.svelte`.
- [ ] **Step 2:** `pnpm test appearance settingsNav` → FAIL.
- [ ] **Step 3:** implémenter : compositions CSS reprises des planches (`.g-arc` … `.g-dune` de `Sable-accueil.dc.html`), réécrites avec `--art-a`/`--art-b` et des couleurs dérivées par `color-mix` ; réglage chargé aussi par la fenêtre du mini-lecteur (`Mini.svelte` relit à `appearance://changed`) ; appelants : `seed={coverSeed(t)} title={t.title}`.
- [ ] **Step 4:** `pnpm test`, `pnpm check`, `.claude/skills/impeccable/scripts/impeccable detect --json --changed` → PASS. Aperçu (`pnpm dev`, données fictives sans pochette) : accueil, bibliothèque, file, barre de lecture et mini-lecteur montrent des pochettes générées ; les morceaux d'un même album partagent la leur ; réglage coupé → icône partout ; capture jointe au rapport.
- [ ] **Step 5:** docs (`CLAUDE.md` : règle des pochettes génératives et du thème par défaut ; `ARCHITECTURE.md` ; feuille de route S1 cochée), commit `feat(covers): generated covers wherever art is missing`.
