# Myvibes — Architecture technique

Version 0.1 — 29 novembre 2026. Remplace la section 21 du cahier des charges
(C# / WPF) : la vision, les principes et le périmètre de la v1.0 restent ceux du cahier.

## 1. Stack retenue

| Couche | Choix | Version vérifiée le 29/11/2026 |
|---|---|---|
| Shell applicatif | **Tauri 2** (stable) | crate `tauri` 2.12 + npm figé en `~2.12` : `tauri-plugin-fs` 2.7 bloque encore la 2.13. Tauri 3 est en alpha : exclu |
| Interface | **Svelte 5** (runes) + TypeScript + Vite, en SPA (pas de SvelteKit) | svelte 5.59, vite 8.4 |
| Composants accessibles | **bits-ui** (headless : comportement + accessibilité, zéro style imposé) | 2.22 |
| Icônes | `@lucide/svelte` | 1.84 |
| Décodage audio | `symphonia` 0.6 (MP3, FLAC, WAV, AAC/ALAC/M4A, OGG Vorbis, WebM/MKV) + `symphonia-opus` (Opus en Rust pur, conforme RFC 8251, pas de C) | 0.6.1 / 0.1.3 |
| Sortie audio | `rodio` 0.23 (`playback` seul) sur `cpal` (WASAPI) : mixage, rééchantillonnage, volume | 0.23 / 0.18.2 |
| Spectre / visualiseur | `rustfft` | 6.4.1 |
| Base locale | SQLite via `rusqlite` (feature `bundled`) | 0.43 |
| Tags | `lofty` | 0.25.5 |
| Surveillance dossiers | (non retenu en v1 : scan incrémental au démarrage + bouton « Analyser ») | — |
| Installation des outils | `ureq` + `sha2` + `zip` (yt-dlp/FFmpeg vérifiés par SHA-256) | 3.5 / 0.11 / 9.9 |
| Touches multimédia / panneau média Windows | `souvlaki` | 0.9.3 |
| Mises à jour signées | `tauri-plugin-updater` (minisign, `scripts/release.ps1`) | 2.14.1 |
| Mode immersif | overlay 3 zones (`ImmersiveMode.svelte`, `immersive.svelte.ts`), largeurs bornées et sauvegardées, plein écran natif restauré à la sortie | — |
| Visualiseurs | le moteur envoie `player://analysis` (48 bandes, 128 points d'onde, niveaux RMS/crête, graves/médiums/aigus) tant qu'un visualiseur est affiché ; `ui/src/lib/viz` : abonnement partagé, réglages, 8 styles en canvas 2D | — |
| Typographie | réglage utilisateur (`typo.ts`, `typo.svelte.ts`) appliqué en variables CSS sur `<body>` ; le thème écrit les siennes sur `<html>`. Polices proposées seulement après détection (comparaison de largeurs). Une seule police livrée avec l'app : Manrope (`@fontsource-variable/manrope`, licence SIL OFL-1.1, importée dans `main.ts`), celle du thème Sable ; rien n'est chargé depuis le réseau | 5.3.2 |
| Comparaison avant/après de l'égaliseur | `SharedEq.bypass` + commande `eqBypass`, jamais enregistrée, remise à zéro au démarrage de l'interface | — |
| Aide contextuelle | `ui/src/lib/help/texts.ts` (données, 3 niveaux) + `ui/Help.svelte` (bits-ui Popover) | — |
| Mesures de performance | `sysinfo` (fonction `system` seule), panneau Ctrl+Maj+M ; pas de mesure GPU | 0.40.4 |
| Bibliothèque de scènes | catalogue compilé dans l'app (`scene_catalog.json`, vidéos libres de Wikimedia Commons vérifiées, voir `docs/SCENES_LICENCES.md`), téléchargement à la demande par identifiant (liste d'hôtes autorisés, 64 Mo au plus, dossier temporaire renommé à la fin), recherche Pixabay facultative avec la clé de l'utilisateur (`scene_search.rs`, réponses gardées 24 h). Pexels et Mixkit exclus (conditions d'utilisation) | `ureq` 3 |
| Arrière-plans | couche indépendante du thème : scène générée, fond d'un thème ou image/vidéo personnelle (`data_dir/scenes`), préréglages thème + fond | — |
| Paroles | fichier importé, `.lrc` local (même nom ou `Artiste - Titre.lrc`), tags (lofty), puis LRCLIB sur accord de l'utilisateur ; trois niveaux de confiance, rapport de recherche, voir § 4.10 | `ureq` 3 |
| Normalisation du volume | `ebur128` (Rust pur) : sonie intégrée EBU R128 et crête d'échantillon, mesurées par `loudness.rs` sur le flux décodé par symphonia, dans un fil en priorité d'arrière-plan ; valeurs dans `myvibes.db` (`loudness`, `peak`, `loudness_mtime`), table en mémoire `Gains` lue par le fil audio (jamais SQLite depuis ce fil) ; gain = −18 LUFS − sonie, plafonné à 1/crête d'échantillon (pas de crête vraie : une hausse de l'égaliseur ou le rééchantillonnage peuvent encore dépasser), appliqué avant l'égaliseur ; une mesure ne vaut que pour le fichier sur lequel elle a été faite (date de modification comparée à la lecture) | 0.1.11 |
| Complétion en ligne | `enrich.rs`, sur accord : recherche d'enregistrements MusicBrainz puis pochette de la Cover Art Archive (redirections limitées à `archive.org`, 5 Mo au plus, JPEG ou PNG vérifié). Champs vides seulement, notés dans `tracks.enriched` pour pouvoir être retirés ; un fichier modifié oublie ce qui avait été complété | `ureq` 3 |
| Modules isolés (phase 9) | `wasmtime` | 51 |
| Téléchargement | `yt-dlp` + `ffmpeg`/`ffprobe` pilotés en sous-processus | binaires officiels |
| Studio (vidéo du mode plein écran) | `studio.rs` : FFmpeg `gfxcapture` (Windows Graphics Capture de la seule fenêtre principale) puis assemblage avec le son du fichier ; encodeur H.264 essayé dans l'ordre NVENC, Quick Sync, AMF, Media Foundation, x264 | FFmpeg récent (copie de Myvibes) |

yt-dlp n'est pas embarqué dans l'installateur : il casse dès qu'une plateforme change et
serait périmé en quelques semaines. Myvibes l'installe à la demande (SHA-256 vérifié), met
sa propre copie à jour une fois par jour quand aucun téléchargement ne tourne (`yt-dlp -U`,
qui vérifie sa signature), et propose « Mettre à jour yt-dlp » dans l'écran Téléchargements
et sur les échecs 403 / anti-robot. Une copie système (winget, pip) n'est jamais modifiée.

Les versions sont relues au moment du `cargo add` / `pnpm add` ; rien n'est figé sans test.

## 1 bis. État au 29/11/2026 (branche `feat/v1-core`)

| Phase | État | Tests |
|---|---|---|
| 0 Audit | fait (`docs/AUDIT_PHASE0.md`) | auto-tests d'origine 50/50 + 40/40 sous PS 5.1 |
| 1 Socle | fait : Tauri + Svelte, tokens, SQLite (3 migrations), logs, fenêtre maison | migrations |
| 2 Lecteur | fait : moteur audio isolé, file, aléatoire/répétition, reprise, SMTC, mini-lecteur | 7 formats décodés, seek, lecture réelle |
| 3 Bibliothèque | fait : scan incrémental, déplacements, recherche sans accents, playlists (intelligentes), favoris, historique, stats, doublons | scan, règles SQL |
| 4 Téléchargements | fait : portage du moteur, seuil minimal, file parallèle/priorité/pause/reprise, vérification CRC, rangement | cas du self-test d'origine portés |
| 5 Thèmes et visuels | fait : 10 thèmes (contraste AA), éditeur, fonds générés/image/vidéo, profils de perf, grille éditable, palette Ctrl+K | validation anti-injection, grille |
| 6 Audio avancé | fait : EQ 5/10 bandes + graves/aigus, visualiseur FFT réel, choix de la sortie | réponse en fréquence, bypass exact |
| 11 Finalisation | partiel : installateur NSIS ; mises à jour signées et édition portable documentée seulement | — |

Aperçu de l'interface sans Rust : `pnpm dev` puis http://localhost:5173 (données fictives, `ui/src/lib/devMock.ts`).

## 2. Découpage

```
myvibes/
  src-tauri/            binaire Tauri : fenêtres, commandes IPC, événements
    src/audio/          moteur audio (thread dédié), EQ, FFT
    src/library/        scan, tags, SQLite, migrations
    src/downloads/      pilotage yt-dlp / ffmpeg   (phase 4)
  ui/
    src/lib/tokens/     design tokens + thèmes
    src/lib/ui/         composants maison (sur bits-ui)
    src/lib/widgets/    widgets du tableau de bord
    src/lib/layout/     grille + mode édition
    src/routes/         écrans
  themes/               10 thèmes de départ (JSON + assets)
  docs/
```

Un seul crate Rust en v1.0, découpé en modules. On passe en workspace multi-crates
seulement quand un module doit être réutilisé ailleurs (Myvibes Developer, phase 9).

## 3. Règle d'or : l'audio ne dépend jamais de l'interface

```
 UI (WebView2)                      Rust (processus principal)
 ┌──────────────┐  invoke("play")   ┌────────────────────────────┐
 │ Svelte       │ ────────────────▶ │ commandes Tauri            │
 │              │                   │    │ canal (crossbeam)      │
 │              │ ◀──── événements  │    ▼                       │
 │              │  état ~10 Hz      │ thread audio : symphonia → │
 │              │  FFT ~30 Hz       │   EQ → cpal (WASAPI)       │
 └──────────────┘  (Channel)        └────────────────────────────┘
```

- Le thread audio possède le décodeur et le flux de sortie ; il ne reçoit que des
  messages (`Play`, `Pause`, `Seek`, `SetEq`…). Il ne bloque jamais sur l'UI.
- La source de vérité de la lecture est Rust. L'UI affiche ce qu'elle reçoit :
  aucune progression simulée (exigence du cahier, §3).
- Conséquence : on peut **recharger toute la WebView** (changement de thème lourd,
  plantage JS) sans couper la musique. C'est le test n°1 de chaque phase.
- Scan, téléchargements et synchro tournent sur des tâches `tokio` séparées.

## 4. Interface : comment garder le contrôle total

« Contrôle entier » vaut à deux niveaux : **nous** contrôlons chaque pixel (pas de
framework visuel imposé), et **l'utilisateur** contrôle l'apparence et la disposition.

### 4.1 Design tokens — une seule source pour tout le style

Tout le CSS de l'app lit des variables ; aucune couleur ni taille en dur dans un composant.

```css
:root {
  --c-bg; --c-surface; --c-surface-2; --c-text; --c-text-dim;
  --c-accent; --c-accent-text; --c-danger; --c-focus;
  --radius-s; --radius-m; --radius-l;
  --space-1 … --space-6;
  --font-ui; --font-display; --font-size-base;
  --blur;                 /* 0 désactive le glassmorphism */
  --surface-opacity;
  --glass;                /* 0 à 1 : bords lumineux et fond plus saturé (dérivés : --edge, --backdrop, --raised) */
  --motion-speed;         /* multiplicateur ; 0 = aucune animation */
  --shadow;
}
```

Un thème n'est **que des données** : il fixe ces variables, un arrière-plan et une
disposition par défaut. Le chargeur valide le JSON puis écrit les variables sur `:root`.
Changer de thème = remplacer des variables : instantané, sans rechargement.

### 4.2 Format de thème (déclaratif, aucun script)

```json
{
  "id": "cyberpunk", "name": "Cyberpunk", "version": 1,
  "tokens": { "c-bg": "#0b0614", "c-accent": "#ff2a6d", "blur": "12px" },
  "background": { "type": "video", "src": "bg.webm", "fallback": "bg.webp" },
  "look": { "material": "holo", "player": "floating", "mini": "holo", "visualizer": "holo",
            "layout": "lecteur", "immersive": "three", "scene": "cyberpunk",
            "universe": "cyberpunk" }
}
```

`look` est l'univers du thème : des **mots choisis dans une liste blanche** (`themes::LOOK`,
reflétée par `ui/src/lib/universe.ts`), jamais du CSS ni du code. `universe.ts` pose
`data-material`, `data-player` et `data-mini` sur `<html>` ; `tokens/materials.css` en déduit
`--edge` et `--panel-overlay`, et `PlayerBar` / `MiniPlayer` ont leurs variantes. Le visualiseur,
la disposition de l'accueil et celle du mode immersif ne sont que **proposés** par le thème :
dès que l'utilisateur choisit les siens, ils restent les siens (Réglages › Apparence permet de
laisser de nouveau le thème choisir). La fenêtre du mini-lecteur recharge thème et typographie
sur l'événement `appearance://changed`. Ajouter un choix = l'ajouter dans `LOOK`, dans
`universe.ts` et écrire son style avec les tokens.

**Composition par univers** (`look.universe`, posé en `data-universe`). Chacun des 14 univers (13 thèmes livrés et le thème intégré) a sa
propre disposition des trois zones (playlist, pochette/titre/commandes, paroles) et son habillage
de la coquille. Tout est dans `ui/src/lib/tokens/universes.css` : (1) les jetons de composition à
leur valeur par défaut (« Cinematic Studio », le thème intégré) ; (2) les règles `.u-*` qui les
lisent, partagées par `ImmersiveMode.svelte` et par les miniatures de Réglages › Apparence
(`ThemePreview.svelte`) : une miniature **est** la composition, dessinée avec un `--u` plus petit,
elle ne peut donc pas mentir ; (3) un bloc par univers. Le DOM du mode immersif est le même
partout : la grille (`grid-template-areas`) décide de la place de chaque zone. Règles :

- les longueurs d'un univers sont des multiples de `--u` (jamais de `px` ni de `vh` bruts) ;
- la grille se déclare sur `.u-zones` (c'est là que vivent `--zl` / `--zr`, largeurs choisies par
  l'utilisateur) ; un jeton qui dépend d'une valeur posée plus bas ne se déclare pas sur `:root` ;
- une zone sans panneau se teinte en `--surface-quiet` (opacité calculée pour AA,
  `--glass-floor-quiet`) : le texte n'est jamais posé à nu sur l'image ; `--frost: 0` la retire de
  la copie floutée ;
- ce qui « tourne » (bobines, disque de Rétro) suit `--p`, la position rapportée par Rust : aucun
  mouvement autonome (règle 1) ;
- exception voulue par le propriétaire : l'univers `orbital` (Futuriste) n'utilise pas ce DOM commun
  en mode immersif mais une scène à lui (`ImmersiveHolo.svelte` : un cadre incliné dans l'espace,
  ses listes dans `HoloBrowse.svelte`, deux galeries de pochettes derrière lui dans
  `HoloGallery.svelte` — un nombre fixe de cartes, quelle que soit la bibliothèque, calcul dans
  `holo.ts` —, de petits panneaux dans `HoloPanels.svelte`), avec un réglage de volume. Le
  défilement des galeries est un décor (coupé comme les fonds animés) ; la lueur du sol suit le
  niveau mesuré par Rust. Ses couleurs, son inclinaison et
  son halo restent des jetons (`--holo-*`, dérivés de l'accent du thème). Elle n'envoie que les
  messages de la barre du lecteur et n'affiche que ce que Rust rapporte ;
- `sable` (thème Sable, pensé pour l'écoute de fond) : matière mate, aucun panneau ni halo, l'accent
  sable réservé à ce qui joue ; en mode immersif la pochette et son titre à gauche, les paroles à
  côté, en grand (leur largeur suit la fenêtre, pas de séparateur), les commandes en bas. Il s'ouvre
  sur la pochette et les paroles (`immersive: player-lyrics`), seul thème livré à ne pas montrer les
  trois zones d'emblée ;
- sous 780 px de large, le mode immersif montre une zone à la fois (onglets), quel que soit l'univers
  (Futuriste y retrouve l'écran commun) ;
- la coquille suit les mêmes jetons : par défaut la barre latérale est nue et les raccourcis (paroles,
  file, mini-lecteur, mode immersif) sont dans la barre du lecteur ; un univers peut faire de la barre
  latérale deux panneaux (`--nav-*`, « Écoutés récemment » avec `--recent-display`), sortir les
  raccourcis dans un rail (`--rail-display`, `--bar-tools`) et cerner le lecteur (`--bar-border`).
  Ces jetons sont réunis sous `[data-shell="panes"]` : Nature (« organic ») a cette coquille
  d'elle-même, et l'utilisateur peut la choisir ou la refuser pour tout thème (Réglages › Apparence,
  réglage `shell.layout`, `universe.ts` › `effectiveShell`) ; le lecteur y devient la pilule ;
- troisième coquille, `[data-shell="ondify"]` (reprise des maquettes Ondify), que Sable prend
  d'elle-même : la barre latérale est un seul panneau teinté, détaché des bords (`--sidebar-*`, jamais
  plus transparent que `--glass-floor`, flou par `use:frosted`), l'élément courant sur un léger fond
  sans cadre ni accent (`--nav-current-*`), et sous la navigation une section « Bibliothèque »
  (`SideLibrary.svelte`, lignes calculées par `sideLibrary.ts` : playlists, artistes et genres réels,
  filtres Tout / Playlists / Artistes / Genres, menu du clic droit par `TrackMenu`) ; en haut de chaque
  page un champ de recherche (raccourci « / ») qui ouvre la Bibliothèque sur ce qui est tapé (recherche
  et page ouverte partagées dans `nav.svelte.ts`), un halo statique de la teinte de la pochette en
  cours (`--content-wash`, dégradé, aucun filtre) ; le lecteur y est la barre flottante (`--bar-bg`) ;
- `--cover-tint` (`coverTint.ts`) est la teinte de la pochette en cours ; `--accent-live` la mêle à
  l'accent du thème (halo, barre de progression) et retombe sur l'accent seul si la pochette est
  absente, grise ou illisible.

**Thème par défaut.** `DEFAULT_THEME` (`appearance.svelte.ts`) vaut `sable` : il ne s'applique que si
`theme.active` est absent (installation neuve, ou utilisateur qui n'a jamais choisi) ; un thème choisi
n'est jamais remplacé, et un thème disparu rend les jetons intégrés (`openingTheme`).

**Pochettes générées.** Un morceau sans pochette, ou dont le fichier image est illisible (`onerror`),
reçoit une pochette dessinée : `genCover.ts` (TypeScript pur, testé) tire d'une graine (`coverSeed` :
le nom de l'album replié quand il est connu, quel que soit l'artiste de chaque morceau — deux albums
du même nom partagent donc leur pochette —, sinon artiste et titre quand l'album est vide ou « Album
inconnu ») une des 11 compositions de la planche Sable (FNV-1a 32 bits) et deux des six couleurs
`--art-*` ; la composition « mot » prend un mot entier de 2 à 6 lettres latines, grecques ou
cyrilliques de ce même nom, album ou titre (sinon les anneaux). Les appelants passent
`{...coverArt(morceau)}`, qui donne graine et nom ensemble. `GenCover.svelte` l'affiche, `tokens/gencover.css` la dessine en dégradés CSS
statiques. Les couleurs `--art-*` sont tirées des jetons du thème (`tokens.css`) ; l'univers `sable`
donne sa palette. Rien n'est écrit sur disque ni en base ; la pochette est décorative (`aria-hidden`).
Réglage `covers.generated` (actif par défaut) ; désactivé, l'icône de note revient partout, mini-lecteur
compris.

Profils de rendu : `perf-eco` coupe vidéos, animations, flou et transitions ; `perf-equilibre`
plafonne les animations et réduit flou et transitions (`--fx-blur`, `--fx-motion`) ; `perf-immersif`
laisse tout.

**Verre sans `backdrop-filter` sur les grandes surfaces.** Un `backdrop-filter` par panneau
oblige le GPU à refaire un flou sur une grande zone pour chacun d'eux. À la place :

- `Background.svelte` dessine une copie de l'arrière-plan dans un canevas de 160 px de large,
  déjà floutée (`ctx.filter`), puis étirée sur la fenêtre. L'image, la vidéo ou le canevas
  d'origine n'existe qu'une fois ; la copie est redessinée dix fois par seconde quand le fond
  bouge, une seule fois sinon.
- Les panneaux de plus de 400 px s'inscrivent avec l'action `use:frosted`
  (`frost.svelte.ts`) ; la copie est découpée à leurs contours (`clip-path: path(…)`,
  `glass.ts` › `frostPath`). Le fond reste net entre les panneaux.
- Un matériau de verre règle la force du flou (`--frost-gain`) et le voile de la couleur de
  fond posé sur la copie (`--frost-veil`) : léger 0,6 / 0,05, standard 1 / 0,2, profond 1,5 / 0,4.
- `appearance.svelte.ts` › `refreshGlass` calcule `--glass-floor` : l'opacité minimale d'un
  panneau pour que `--on-glass-dim` reste à 4,5:1, que le fond montre du blanc ou du noir
  (`glass.ts` › `glassFloor`). Les jetons `--surface` et `--surface-2` ne descendent pas dessous.
- Sur GPU intégré avec un fond animé, verre léger et verre profond se replient sur le verre
  standard (`effectiveMaterial`).

Non mesuré à ce jour sur la machine de référence : à relever avec Ctrl+Maj+M avant d'annoncer un
gain.

**Lecteur en pilule** (`look.player = "pill"`) : capsule centrée, commandes à gauche, titre et fine
ligne de progression au centre, outils à droite ; même composant `PlayerBar`, réagencé en CSS.

Validation côté Rust avant application :
- uniquement des clés de tokens connues, valeurs filtrées par type (couleur, longueur,
  nombre) — **pas de CSS libre**, donc pas d'injection ni d'`url()` vers l'extérieur ;
- assets uniquement depuis le dossier du thème (chemins canonisés, `..` refusé) ;
- contraste texte/fond calculé : avertissement sous 4.5:1 (WCAG AA).

La CSP Tauri interdit tout script et toute ressource distante.

### 4.3 Composants maison sur bits-ui

bits-ui fournit le comportement (clavier, focus, ARIA) de Menu, Dialog, Slider,
Tooltip, Tabs, Select, ContextMenu ; nous écrivons 100 % du style avec les tokens.
Liste des composants v1 : `Button`, `IconButton`, `Slider` (volume, seek, EQ),
`Menu`, `ContextMenu`, `Dialog`, `Tooltip`, `Tabs`, `Select`, `Toggle`, `Toast`,
`Help` (aide à trois niveaux), `VirtualList` (maison : bibliothèque de 50 000 titres à 60 fps).

Menu d'un morceau : `TrackMenu.svelte` (bits-ui `ContextMenu`), le même dans toutes les listes.
Chaque liste lui dit seulement quelle ligne est sous le pointeur (`find`) ; les dialogues qu'il
ouvre gardent leur propre morceau, car le menu se referme avant eux. Le sous-menu des playlists a
son propre portail : rendu dans le menu parent, qui défile, il était rogné au bord de celui-ci.
Les cartes d'album, d'artiste et de genre de la bibliothèque ont le même menu (`GroupEntry`) : il
agit alors sur tous leurs morceaux, lus à l'ouverture. Le cœur de la barre de lecture relit le
favori dans la bibliothèque à chaque changement (`libState.favorites`).
Le menu contextuel de la WebView est neutralisé partout sauf dans les champs de saisie
(`trackMenu.ts` › `quietNativeMenu`, appelé une fois par fenêtre dans `main.ts`).

Une page interne `/dev/galerie` affiche chaque composant dans chacun des 10 thèmes :
c'est notre outil de contrôle visuel avant chaque livraison.

### 4.4 Disposition : grille de widgets éditable

- Accueil = grille CSS de 12 colonnes ; chaque widget a `{id, x, y, w, h, visible}`.
- Bouton « Modifier la disposition » : poignées de déplacement/redimensionnement en
  pointer events, aimantation à la grille, **et** au clavier (flèches = déplacer,
  Maj+flèches = redimensionner) pour l'accessibilité.
- Prévisualisation avant application, annuler/rétablir, plusieurs dispositions
  enregistrées, « revenir au défaut ». Stockage en SQLite.
- Widgets v1 : lecteur, file d'attente, récents, playlists, favoris, artistes/albums,
  visualiseur, statistiques simples, raccourcis.

### 4.5 Fenêtre

- Fenêtre sans bordure (`decorations: false`) avec barre de titre maison : le look est
  entièrement à nous.
  Limite connue : le survol du bouton « agrandir » n'ouvre pas les Snap Layouts de
  Windows 11 ; Win+flèches et le glisser vers les bords fonctionnent.
- Mini-lecteur = seconde fenêtre Tauri, toujours au premier plan, même moteur audio. Elle est
  ouverte par la commande Rust `open_mini`, sous verrou : Tauri n'enregistre une fenêtre qu'après
  l'avoir créée, deux demandes rapprochées depuis l'interface en ouvraient donc deux.
- Zone de notification + panneau média Windows (souvlaki) + touches multimédia.
- Boutons Précédent / Lecture-Pause / Suivant sous l'aperçu de la barre des tâches
  (`taskbar.rs`, `ITaskbarList3`) : ajoutés quand Windows envoie `TaskbarButtonCreated` (et de
  nouveau si l'Explorateur redémarre), clics envoyés au moteur audio sans passer par la WebView,
  icône du milieu calée sur l'état du moteur, glyphes dessinés selon le mode clair ou sombre de
  Windows.
- Mode immersif : l'interface normale n'est plus dessinée du tout pendant qu'il est ouvert
  (`display: none` sur la coquille), seul l'arrière-plan reste derrière les zones.

### 4.6 Contrôle par l'utilisateur

- Palette de commandes (Ctrl+K) : toute action de l'app y est accessible.
- Raccourcis clavier tous réassignables.
- Réglages : dix écrans (Apparence, Fond, Scènes, Typographie, Audio, Visualiseur, Bibliothèque,
  Téléchargements, Aide, À propos) sous un bandeau d'onglets ; seul l'écran ouvert défile, en
  colonne centrée de 650 px, libellés à gauche et contrôles à droite. `settingsNav.ts` décrit les
  écrans et ce que la recherche en sait ; les onglets qui ne tiennent pas passent dans un menu.
  Clavier : flèches, Début et Fin entre les onglets et le bouton du menu, Tab entre dans l'écran.

### 4.7 Performance sur la machine de référence (i3-8130U, UHD 620)

- Classe sur `<html>` : `perf-eco` / `perf-equilibre` / `perf-immersif`.
  - Éco : `--blur: 0`, `--motion-speed: 0`, fond image fixe, visualiseur simplifié (style minimal, une mesure sur trois).
  - Équilibré : flou léger, fond vidéo en 720p, visualiseur au détail « Normal » au plus.
  - Immersif : tout activé.
- Rétrogradation automatique : mesure du temps de frame (`requestAnimationFrame`) ;
  au-delà de 25 ms en moyenne sur 3 s, on descend d'un cran dans l'ordre du cahier
  (§8 : animations → vidéo → effets → suspension → avertissement).
- Fenêtre réduite ou cachée : vidéo en pause, visualiseur arrêté, flux FFT coupé.
- `prefers-reduced-motion` respecté.
- Budget à mesurer en phase 1 (pas de chiffre annoncé avant) : démarrage, RAM
  WebView2 avec fond vidéo, CPU au repos pendant la lecture.

### 4.8 Accessibilité

Navigation complète au clavier, focus toujours visible (`--c-focus`), contrastes
vérifiés à la validation des thèmes, libellés ARIA sur tous les boutons icônes,
tailles de cible ≥ 32 px.

### 4.9 Studio d'enregistrement (phase 1)

Écran « Studio » (`views/Studio.svelte`, `studio.svelte.ts`, `src-tauri/src/studio.rs`) : un morceau de la
bibliothèque devient un MP4 (H.264 + AAC) qui montre le mode plein écran tel qu'il s'affiche.

Ce Studio intégré part dans une application séparée, **MyVibes Studio** (dépôt `myvibes-studio`), qui
parle à Myvibes par un pont local (`src-tauri/src/bridge.rs`, protocole décrit dans `docs/PONT_STUDIO.md`) :
tube nommé réservé au compte Windows, preuve mutuelle d'un secret, aucune lecture de la base par Studio.
Myvibes garde seul la lecture, la file et le mode plein écran ; Studio filme sa fenêtre. Le Studio intégré
reste en place tant que MyVibes Studio n'a pas été validé (phase 9 de la migration).

- L'interface charge le morceau en pause à 0:00, coupe la répétition, ouvre le mode immersif, attend polices
  et 1,5 s, puis appelle `studio_start`. Rust lance FFmpeg (`gfxcapture`, sans curseur, mise à l'échelle par la
  carte graphique, images horodatées à l'horloge murale) et n'envoie `Play` qu'une fois la première image prise.
- Le son vient du fichier du morceau, pas de la carte son : ni écho ni autre application, mais sans égaliseur,
  normalisation ni volume. Il est décalé de l'écart mesuré entre la première image (`start:` de FFmpeg) et
  l'origine de la lecture (médiane de « heure d'émission − position » des états du moteur, relevés par
  `studio::observe` dans `event_sink`, sans attente sur le fil audio). Écart relevé sur un PC NVIDIA :
  6 à 13 ms ; pas encore relevé sur la machine de référence.
- Fin réelle du morceau = vidéo complète. Pause, saut, autre morceau, sortie du plein écran, fenêtre masquée ou
  bouton Arrêter = vidéo finalisée, marquée incomplète. Capture intermédiaire en MKV dans le dossier de
  destination, supprimée après assemblage (gardée si l'assemblage échoue) ; nom `Artiste - Titre.mp4`, jamais
  par-dessus un fichier existant (`downloads::place_new`).
- Pendant la capture : progression sur le bouton de la barre des tâches (`taskbar::set_progress`), notifications
  masquées et un voile transparent contre les survols (`App.svelte`). Rien n'est ajouté au mode plein écran.
- Hors phase 1 : tirage au hasard, suggestion de thème, historique, 9:16, publication.

### 4.10 Paroles

`src-tauri/src/lyrics.rs` (`lyrics::lookup`, bloquant, appelé par les commandes dans `spawn_blocking`) et
`ui/src/lib/LyricsView.svelte`.

- Ordre : fichier importé par l'utilisateur, marque « instrumental », fiche LRCLIB choisie (copie sur
  disque), `.lrc` du même nom, `Artiste - Titre.lrc` dans le même dossier
  (nom tiré des tags, caractères interdits par Windows retirés), paroles des tags, puis LRCLIB si
  `lyrics.online` vaut `1`. Fichiers `.lrc` lus en UTF-8 (avec ou sans BOM), UTF-16 avec BOM, sinon
  Windows-1252. Un texte sans horodatage reste « non synchronisé » : aucun minutage n'est inventé.
- LRCLIB : fiche exacte (`/api/get`, artiste + titre + album + durée), puis recherche artiste + titre, titre
  seul, mots-clés ; arrêt dès qu'un résultat sûr est trouvé, 250 ms entre deux requêtes d'une même recherche.
  Client identifié (`Myvibes/<version> (https://github.com/Leloucher95/myvibes)`), rien sur l'utilisateur.
  404 = rien ; 429 = attente `Retry-After` notée dans `lyrics/rate-limit` et respectée par toutes les
  recherches, jamais d'attente dans une commande ni de nouvel essai automatique ; 5xx, réseau, délai =
  erreur affichée, jamais mise en cache.
- Confiance : **haute** (affichée) = note ≥ 0,80, titre ≥ 0,80, artiste ≥ 0,60, même version, durée à 5 s
  près ; **moyenne** (proposée « Paroles probables trouvées : vérifier », affichée seulement après
  confirmation) = note ≥ 0,55, titre et artiste ≥ 0,50, durée à 20 s près, autre version possible ;
  **basse** = rien. Les seuils s'appliquent ensemble : une bonne note ne rattrape jamais un titre ou un
  artiste trop différents. Live, remix, acoustique, accéléré, ralenti, nightcore, karaoké, reprise ne sont
  jamais pris pour la version studio (ni l'inverse).
- Cache dans `<données>/lyrics/` (préfixe `v5`, clé artiste + titre + album + durée arrondie) : réponse
  trouvée gardée jusqu'à « Relancer la recherche », absence de résultat gardée 7 jours. Choix de
  l'utilisateur dans `choices.json` (fiche choisie, rejet, instrumental, fichier importé), corrections de
  recherche dans `corrections.json`, textes importés dans `imported/`. Rien n'est jamais écrit dans le
  fichier audio, ses tags ni son dossier.
- Chaque recherche rend un rapport (sources vérifiées, requêtes et nombre de résultats, métadonnées
  utilisées, raison probable) affiché quand aucune parole n'est montrée ; en mode immersif, une seule ligne.

**Pourquoi LRCLIB seul.** C'est la seule source de paroles synchronisées dont l'API publique est
documentée, gratuite, sans clé ni compte, et qui accepte des clients identifiés. Les sites de paroles
(Genius, AZLyrics…) ne s'utilisent qu'en lisant leurs pages, et les API de Musixmatch, NetEase ou des
plateformes de streaming sont privées ou réservées à des partenaires : les utiliser contournerait leurs
conditions (règle 6). MusicBrainz décrit les morceaux, il ne fournit pas de paroles. L'abstraction
`LyricsProvider` (identifiant, nom, recherche, fiche par identifiant, paroles synchronisées ou non, note de
licence et de stockage) n'a qu'une implémentation.

**Ajouter un fournisseur sous licence** demanderait : une API officielle et ses conditions notées ici
(droit d'afficher, de garder une copie locale, durée de cache, mention obligatoire) ; une clé fournie par
l'utilisateur dans les réglages, gardée dans les données de l'app, jamais écrite dans le code ni le dépôt ;
le respect de ses limites de débit ; une nouvelle implémentation de `LyricsProvider` avec ses tests sans
réseau, et son identifiant dans la clé de cache.

## 5. Données

SQLite unique dans le dossier de données (`%APPDATA%\Myvibes` en installé,
`.\data` à côté de l'exe en portable — détecté par la présence d'un fichier
`portable.flag`). Migrations versionnées et testées dès la phase 1 ; la quatrième ajoute aux
titres la sonie mesurée (`loudness`, `peak`, `loudness_mtime`) et la trace de la complétion en
ligne (`mbid`, `enriched`), sans toucher aux données existantes (test dédié).
Les fichiers audio ne sont jamais déplacés ni copiés sans accord explicite, et rien n'y est écrit.

Playlists manuelles : `playlist_add` renvoie le nombre de titres réellement ajoutés ; un titre
déjà présent n'est pas ajouté une seconde fois, une playlist intelligente refuse l'ajout.
`library_track` renvoie un titre par son identifiant (la file d'attente ne transporte que ce
qu'il faut au moteur pour lire).

Nettoyage (Réglages › Nettoyage, `library/cleanup.rs`, `CleanupSettings.svelte`) :
- **Titres génériques** (`is_generic` : « AUD », « Track 01 »…) : les tags du fichier sont relus
  par `scan::read_meta` ; un tag titre fiable devient une proposition, sinon l'utilisateur saisit
  le titre (rien n'est deviné). Seule la base est corrigée ; la cinquième migration (`title_fixes`)
  garde les valeurs d'avant pour « Annuler les corrections ». Aucun fichier n'est renommé.
- **Doublons** : groupes par artiste + titre + durée à 2 s près, plus empreinte SHA-256 des seuls
  fichiers de même taille, lue en tâche de fond hors du verrou de la base. Même empreinte =
  « copie identique », sinon « version différente ». Rien n'est coché d'avance et il reste
  toujours un fichier par groupe.
- **Suppression** : corbeille Windows (`recycle`, refusée hors disque fixe), jamais de suppression
  directe. Le morceau reste en base, marqué `missing` : playlists, favoris et historique
  reviennent au scan suivant si le fichier est restauré.

## 6. Moteur de téléchargement existant

Phase 0 : lecture complète de `Immersion.ps1`, `Sources_Etendues.ps1` et du `.bat`,
inventaire des appels yt-dlp/ffmpeg, et exécution de leurs auto-tests
(`-SelfTest`) sous Windows PowerShell 5.1.
Phase 4 : port en Rust de la logique (recherche, analyse des flux réels, sélection
par profil et seuil, vérification ffprobe, rangement, historique). Rangement : le fichier vérifié
est déposé directement dans le dossier choisi, sous le nom `Artiste - Titre.ext`, sans sous-dossier
et sans jamais écraser un fichier existant (les fichiers déjà rangés par artiste restent où ils sont). Les 50 + 40
auto-tests existants deviennent nos tests de non-régression.
Règle conservée : jamais d'étiquette « Atmos » / « Hi-Res » sans preuve lue dans
le flux ; aucun contournement de DRM, d'authentification ou d'abonnement.

## 7. Ordre de travail v1.0

| Phase | Livrable vérifiable |
|---|---|
| 0 Audit | Rapport sur les scripts + auto-tests exécutés sous Windows |
| 1 Socle | App Tauri vide, tokens, 1 thème, fenêtre maison, SQLite + migrations, logs, mesure RAM/CPU |
| 2 Lecteur | Lecture des 7 formats, file, seek, volume, touches multimédia ; test « recharger la WebView sans coupure » |
| 3 Bibliothèque | Scan incrémental, VirtualList, recherche, playlists, favoris, historique |
| 4 Téléchargements | Port du moteur, file d'attente, profils de qualité, seuil minimal |
| 5 Thèmes et visuels | 10 thèmes, galerie, grille de widgets éditable, profils de perf |
| 6 Audio avancé | EQ, visualiseur réel, choix du périphérique |
| 11 Finalisation | Installateur NSIS, portable, mises à jour signées, sauvegarde |

Phases 7 à 10 (cloud, assistant, modules WASM, admin, communauté) : après la v1.0.
