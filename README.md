# Myvibes

Myvibes est un lecteur musical pour Windows. Il lit la musique locale de l'utilisateur, la range dans une bibliothèque, télécharge depuis des sources autorisées et permet de changer entièrement l'apparence de l'application grâce à des thèmes décrits par des données. Il vise Windows 10 et 11 en 64 bits ; la machine de référence pour la fluidité visuelle est un HP 250 G7 (Intel i3-8130U, Intel UHD 620, 12 Go de mémoire, Windows 11).

L'application est écrite en français. Le code, les identifiants et les messages de commit sont en anglais.

## Architecture

Myvibes repose sur trois éléments :

- **Une coquille Tauri 2** qui crée les fenêtres, expose les commandes IPC et diffuse les événements.
- **Une interface Svelte 5** (runes, TypeScript, Vite, en application monopage sans SvelteKit). Le comportement et l'accessibilité des composants viennent de [bits-ui](https://bits-ui.com) ; le style est entièrement maison et ne lit que des design tokens (`ui/src/lib/tokens`). Aucune couleur, aucun rayon ni aucune durée n'est écrit en dur dans un composant.
- **Un moteur audio en Rust** qui vit dans son propre thread. Ce thread possède le décodeur et le flux de sortie et ne reçoit que des messages (lecture, pause, déplacement, réglage de l'égaliseur, etc.). Rust est la source de vérité de la lecture : l'interface affiche ce qu'elle reçoit et n'invente aucune progression. Recharger la WebView ne coupe donc jamais la musique.

```
 Interface (WebView2)                  Rust (processus principal)
 ┌──────────────┐   invoke(...)      ┌─────────────────────────────┐
 │ Svelte 5     │ ─────────────────▶ │ commandes Tauri             │
 │              │                    │   │ canal de messages       │
 │              │ ◀───── événements  │   ▼                         │
 │              │  état, analyse     │ thread audio : symphonia →  │
 └──────────────┘                    │   égaliseur → rodio / cpal  │
                                     └─────────────────────────────┘
```

Le décodage utilise `symphonia` (avec `symphonia-opus` pour Opus), la sortie `rodio` sur `cpal` (WASAPI), l'analyse spectrale `rustfft`, la base locale SQLite (`rusqlite`), la lecture des tags `lofty`. Le détail des choix et de leurs versions est dans [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md).

### Carte des modules

| Emplacement | Rôle |
|---|---|
| `src-tauri/src/audio/` | moteur audio (thread dédié), file de lecture, source de décodage, égaliseur et traitement du signal |
| `src-tauri/src/library/` | scan incrémental, tags, playlists intelligentes (règles converties en SQL) |
| `src-tauri/src/db.rs` | SQLite et migrations versionnées |
| `src-tauri/src/downloads/` | recherche, classement et téléchargement via `yt-dlp` et `ffmpeg` pilotés en sous-processus |
| `src-tauri/src/themes.rs` | validation des thèmes (clés de tokens connues, liste blanche `LOOK`, assets confinés) |
| `src-tauri/src/scenes.rs`, `scene_search.rs`, `scene_catalog.json` | bibliothèque de scènes animées et recherche Pixabay facultative |
| `src-tauri/src/lyrics.rs` | paroles synchronisées |
| `src-tauri/src/loudness.rs` | mesure de sonie (EBU R128) en arrière-plan et gain de normalisation |
| `src-tauri/src/enrich.rs` | complétion facultative de l'album, de l'année et de la pochette (MusicBrainz, Cover Art Archive) |
| `src-tauri/src/media_keys.rs`, `taskbar.rs` | touches multimédia et panneau média Windows ; boutons de l'aperçu de la barre des tâches |
| `src-tauri/src/perf.rs`, `paths.rs` | panneau de mesures (Ctrl+Maj+M) ; dossiers de données et mode portable |
| `ui/src/lib/tokens/` | design tokens, matériaux, thèmes |
| `ui/src/lib/ui/` | composants maison sur bits-ui (bouton, curseur, liste virtuelle, menu déroulant, aide contextuelle…) |
| `ui/src/lib/views/` | écrans : accueil, bibliothèque, playlists, favoris, téléchargements, réglages |
| `ui/src/lib/viz/` | visualiseurs (dessin à partir des mesures envoyées par Rust) |
| `ui/src/lib/layout.svelte.ts` | grille de widgets de l'accueil |
| `themes/` | thèmes livrés avec l'application (`theme.json` et assets) |
| `legacy/` | téléchargeur d'origine (PowerShell), conservé comme référence et non modifié |

## Fonctionnalités

**Lecture locale.** Formats pris en charge par le moteur : MP3, FLAC, WAV, AAC/ALAC/M4A, OGG Vorbis, Opus, WebM/MKV. File d'attente, lecture aléatoire, répétition, reprise de la lecture, choix du périphérique de sortie.

**Bibliothèque.** Scan incrémental des dossiers, recherche insensible aux accents, playlists manuelles et intelligentes (définies par des règles), favoris, historique d'écoute, statistiques et détection de doublons. La liste de titres est virtualisée. Un clic droit sur un morceau, dans n'importe quelle liste (bibliothèque, file d'attente, playlists, résultats de recherche, accueil), ouvre le même menu : lire maintenant, lire ensuite, ajouter à la file d'attente, ajouter à une playlist existante ou nouvelle, favoris, correction des informations. Un morceau n'entre qu'une fois dans une playlist. Ce menu est celui de l'application : le menu contextuel du navigateur n'apparaît que dans les champs de saisie, pour copier et coller.

**Téléchargements.** File d'attente parallèle avec priorité, pause et reprise ; vérification de l'intégrité du fichier obtenu ; le fichier est déposé directement dans le dossier choisi, sous le nom `Artiste - Titre`, sans sous-dossier, et jamais par-dessus un fichier existant. `yt-dlp` et `ffmpeg` ne sont pas embarqués : Myvibes les installe à la demande, avec vérification SHA-256. Cadre légal, tel que décidé pour ce projet (voir [`docs/AUDIT_PHASE0.md`](docs/AUDIT_PHASE0.md), section 5) :

- aucun contournement de DRM, d'authentification, d'abonnement ou de protection de plateforme ;
- aucun cookie, aucun compte ; les contenus privés, réservés aux membres ou soumis à restriction d'âge sont refusés ;
- les sources explicitement téléchargeables (par exemple Bandcamp gratuit, Internet Archive, Jamendo, SoundCloud lorsque l'artiste autorise le téléchargement, contenus sous licence Creative Commons) sont signalées comme telles dans les résultats ;
- YouTube est une source autorisée pour un usage personnel. Un avertissement (responsabilité de l'utilisateur, droits d'auteur, conditions des plateformes) s'affiche obligatoirement avant le premier téléchargement et reste consultable dans les réglages. Le respect des droits sur les contenus téléchargés incombe à l'utilisateur.

**Univers et thèmes.** Un thème est un fichier `theme.json` : des valeurs de tokens, un arrière-plan et un « univers » (`look`) choisi dans une liste blanche. Il est validé côté Rust ; il ne contient ni CSS libre, ni script, et ses assets restent confinés à son dossier. Douze thèmes sont livrés (AMOLED, Anime, Cyberpunk, Futuriste, Gaming, Glassmorphism, Live Wallpaper, Minimaliste, Nature, Rétro, Verre, Vert). Les matériaux de verre existent en trois niveaux (léger, standard, profond). Les grandes surfaces n'utilisent pas `backdrop-filter` : une copie réduite et floutée de l'arrière-plan est affichée derrière les panneaux. Le contraste du texte sur ces panneaux est calculé pour rester conforme à AA. Une typographie personnalisée et un éditeur de thème complètent le tout.

**Scènes animées.** Arrière-plan indépendant du thème : scène générée, fond d'un thème, image ou vidéo personnelle, ou scène téléchargée. Le catalogue (vidéos de Wikimedia Commons) ne livre aucune vidéo dans l'installateur : une scène n'est téléchargée que sur demande, par identifiant et depuis une liste d'hôtes autorisés. Une recherche Pixabay est possible avec la clé personnelle de l'utilisateur. Sources, auteurs et licences : [`docs/SCENES_LICENCES.md`](docs/SCENES_LICENCES.md).

**Paroles synchronisées.** Fichier `.lrc` local, tags du fichier, puis [LRCLIB](https://lrclib.net) uniquement avec l'accord de l'utilisateur. Les candidats sont notés, le choix ou le rejet est mémorisé par morceau, un décalage peut être réglé par morceau.

**Visualiseurs.** Huit styles dessinés en canevas 2D, uniquement à partir des mesures (spectre, onde, niveaux) envoyées par le moteur Rust. Sans mesure, rien ne bouge.

**Mode immersif.** `F11` : trois zones en plein écran (bibliothèque et file d'attente, lecture en cours, paroles), sans le reste de l'interface. L'ouvrir ou le quitter n'interrompt jamais la lecture.

**Mini-lecteur.** Seconde fenêtre toujours au premier plan, sur le même moteur audio.

**Intégration Windows.** Touches multimédia et panneau média du système, boutons Précédent / Lecture-Pause / Suivant sous l'aperçu de la barre des tâches.

**Égaliseur.** 5 ou 10 bandes avec réglage des graves et des aigus, et comparaison avant/après.

**Palette de commandes.** `Ctrl+K` donne accès aux actions de l'application.

**Accessibilité.** Utilisation complète au clavier, focus visible, contraste AA : calculé dans l'éditeur de thème et à l'import d'un thème (couleurs translucides comprises), et garanti sur les panneaux de verre par une opacité minimale.

**Honnêteté des étiquettes audio.** Débit, échantillonnage et qualité ne sont affichés que s'ils sont lus dans le flux (symphonia, ffprobe). Un titre de vidéo ne vaut pas preuve.

**Volume égal d'un morceau à l'autre.** Option de **Réglages › Audio**, désactivée par défaut. Myvibes mesure une fois la sonie de chaque morceau (sonie intégrée EBU R128 et crête d'échantillon), dans un fil d'exécution en arrière-plan, puis applique à la lecture le gain qui ramène le morceau au niveau de référence ReplayGain 2.0 (−18 LUFS) ; une hausse est plafonnée pour que la crête d'échantillon mesurée ne dépasse pas la pleine échelle. Les mesures sont gardées dans `myvibes.db` : rien n'est écrit dans les fichiers audio. Un morceau qui n'est pas encore mesuré est lu tel quel, et seules des valeurs réellement mesurées sont affichées.

**Informations manquantes.** Option de **Réglages › Bibliothèque**, désactivée par défaut car elle envoie l'artiste et le titre des morceaux incomplets à [MusicBrainz](https://musicbrainz.org) (la pochette vient de la Cover Art Archive). Seuls les champs vides (album, année, pochette) sont remplis, dans la bibliothèque uniquement, et seulement si le titre, l'artiste et la durée concordent avec le fichier — et l'album, quand le fichier en indique un ; dans le doute, rien n'est rempli. Ce qui a été complété peut être retiré d'un clic.

## Installation (Windows)

### Installateur

Les installateurs NSIS sont nommés `Myvibes_<version>_x64-setup.exe`. Les versions publiées se trouvent sur la page des [releases](https://github.com/Leloucher95/myvibes/releases) du dépôt.

### Mises à jour signées

Les mises à jour utilisent `tauri-plugin-updater` : chaque installateur est signé, et l'application vérifie la signature avec la clé publique intégrée à sa configuration. L'application contrôle les mises à jour une fois par jour ; le bouton de **Réglages › À propos** lance le contrôle à la demande. L'installation passe par l'installateur NSIS en mode passif.

Le flux de mise à jour est lu à l'adresse `https://github.com/Leloucher95/myvibes/releases/latest/download/latest.json`. **Le dépôt étant actuellement privé, ce lien n'est pas accessible sans compte** : tant que les releases ne sont pas publiques (dépôt public, ou dépôt dédié aux releases avec un `endpoints` modifié), les mises à jour automatiques ne fonctionnent pas pour les installations existantes.

### Édition portable

Placer un fichier nommé `portable.flag` à côté de l'exécutable. Les données sont alors stockées dans le dossier `data\` voisin de l'exécutable, et le contrôle automatique des mises à jour est désactivé.

### Emplacement des données

En installation normale :

- données et base : `%APPDATA%\app.myvibes.desktop` (base `myvibes.db`) ;
- journaux : `%LOCALAPPDATA%\app.myvibes.desktop\logs`.

Les fichiers audio de l'utilisateur ne sont jamais déplacés, renommés ni supprimés sans son accord.

## Compilation depuis les sources

### Prérequis

- Windows 10 ou 11 en 64 bits, avec le runtime WebView2 (fourni avec Windows 11).
- Node.js et [pnpm](https://pnpm.io). Aucune version précise n'est imposée par `package.json`.
- Une chaîne d'outils Rust stable et récente (le crate utilise l'édition 2024), avec les outils de compilation C++ de Visual Studio pour la cible MSVC : ce sont les prérequis habituels de Tauri sous Windows.

### Développement

```powershell
pnpm install
pnpm tauri dev      # interface et application, rechargement à chaud
pnpm dev            # interface seule dans un navigateur : http://localhost:5173
```

`pnpm dev` utilise des données fictives (`ui/src/lib/devMock.ts`) ; toute nouvelle commande Tauri doit y être ajoutée.

### Installateur signé

```powershell
powershell -File scripts\release.ps1                 # installateur signé et latest.json
powershell -File scripts\release.ps1 -Notes "…"      # avec notes de version
powershell -File scripts\release.ps1 -Publish        # crée aussi la release GitHub v<version>
```

Le résultat se trouve dans `src-tauri\target\release\bundle\nsis\`. `pnpm tauri build` seul échoue tant que la variable d'environnement `TAURI_SIGNING_PRIVATE_KEY` n'est pas définie, car les artefacts de mise à jour sont activés : le script la renseigne à partir de la clé privée. Cette clé est `%USERPROFILE%\.tauri\myvibes.key`, **hors du dépôt** ; elle ne doit jamais être commitée ni affichée, et sa perte interdirait toute mise à jour des installations existantes. La version à publier se règle dans `src-tauri/tauri.conf.json`.

### Tests et vérifications

```powershell
# Rust (depuis src-tauri)
cargo fmt
cargo clippy --all-targets -- -D warnings
cargo test
cargo test -- --ignored --test-threads=1   # tests nécessitant une sortie audio ou FFmpeg

# Interface (depuis la racine)
pnpm check    # svelte-check
pnpm test     # vitest
```

Les tests marqués `--ignored` doivent tourner un par un : deux ouvertures simultanées de la carte son échouent.

## Principes

- **L'audio ne dépend pas de l'interface.** Le moteur est un thread Rust qui reçoit des messages ; recharger la WebView ne coupe pas la musique. Aucune opération lourde (scan, réseau, téléchargement) sur le thread de l'interface.
- **Les thèmes sont des données.** JSON validé par Rust, clés connues seulement, pas de CSS libre, pas de script, assets confinés au dossier du thème. Le style de l'application passe uniquement par les design tokens.
- **Honnêteté audio.** Jamais d'étiquette Dolby Atmos, Hi-Res ou spatial sans preuve lue dans le flux.
- **Données de l'utilisateur.** Migrations SQLite versionnées et testées ; aucun fichier audio déplacé, renommé ou supprimé sans accord.
- **Légalité.** Aucun contournement de DRM, d'authentification ou d'abonnement ; ni cookie ni compte.
- **Accessibilité.** Tout est utilisable au clavier, focus visible, contraste AA.

## Documentation

- [`docs/CAHIER_DES_CHARGES.txt`](docs/CAHIER_DES_CHARGES.txt) : vision et exigences (sa section 21, « C#/WPF », est remplacée par l'architecture ci-dessous).
- [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md) : stack, découpage, interface, phases.
- [`docs/AUDIT_PHASE0.md`](docs/AUDIT_PHASE0.md) : audit du téléchargeur d'origine et politique des sources.
- [`docs/SCENES_LICENCES.md`](docs/SCENES_LICENCES.md) : sources et licences des scènes.
- [`CLAUDE.md`](CLAUDE.md) : règles de travail du dépôt et commandes.
