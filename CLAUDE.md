# Myvibes

Lecteur musical Windows (Tauri 2 + Svelte 5 + Rust) : lecteur local, bibliothèque,
téléchargement depuis des sources autorisées, thèmes entièrement personnalisables.

- Vision et exigences : `docs/CAHIER_DES_CHARGES.txt` (la section 21 « C#/WPF » est
  remplacée par `docs/ARCHITECTURE.md`).
- Architecture, stack, plan UI et ordre des phases : `docs/ARCHITECTURE.md`. À lire
  avant tout changement de structure ; le mettre à jour si une décision change.
- `legacy/` : le téléchargeur d'origine (`telechargeur-complet.bat`, `Immersion.ps1`,
  `Sources_Etendues.ps1`). Référence de la phase 0/4 : **ne pas modifier**, ne pas
  supprimer. Ses auto-tests : `powershell -File legacy\Immersion.ps1 -SelfTest`.
- `docs/AUDIT_PHASE0.md` : spécification du moteur à porter, défauts à ne pas reprendre,
  décision juridique sur les sources.

## Langue

L'utilisateur parle français : réponses, docs et textes de l'interface en français.
Code, noms d'identifiants et messages de commit en anglais.

## Machine de référence

HP 250 G7 — i3-8130U, Intel UHD 620, 12 Go RAM, Windows 11. Toute fonctionnalité
visuelle doit rester fluide dessus. Ne jamais annoncer un chiffre de performance
qui n'a pas été mesuré.

## Règles non négociables

1. **L'audio ne dépend pas de l'UI.** Le moteur audio vit dans un thread Rust qui ne
   reçoit que des messages. Recharger la WebView ne doit jamais couper la musique.
   Rust est la source de vérité de la lecture : l'UI n'invente aucune progression.
2. **Aucune opération lourde sur le thread UI ni dans une commande Tauri synchrone**
   (scan, téléchargement, I/O réseau → tâches async).
3. **Les thèmes sont des données.** JSON validé côté Rust, clés de tokens connues
   uniquement, pas de CSS libre, pas de script, assets confinés au dossier du thème.
4. **Style uniquement via les design tokens** (`ui/src/lib/tokens`). Pas de couleur,
   rayon ou durée en dur dans un composant.
5. **Honnêteté audio** : jamais d'étiquette Dolby Atmos / Hi-Res / spatial sans preuve
   lue dans le flux (ffprobe / symphonia). Un titre de vidéo n'est pas une preuve.
6. **Légal** : aucun contournement de DRM, d'authentification, d'abonnement ou de
   protection de plateforme ; jamais de cookies ni de compte. YouTube est une source
   autorisée (usage personnel, décision du propriétaire) avec avertissement obligatoire
   avant le premier téléchargement — voir `docs/AUDIT_PHASE0.md` §5.
7. **Données utilisateur** : migrations SQLite versionnées et testées ; ne jamais
   déplacer, renommer ou supprimer un fichier audio de l'utilisateur sans accord.
8. **Accessibilité** : tout est utilisable au clavier, focus visible, contraste AA.

## Conventions

- Un seul crate Rust (`src-tauri`) découpé en modules ; pas de nouveau crate ni de
  couche d'abstraction sans besoin démontré.
- Composants UI : bits-ui (comportement) + style maison. Pas d'autre bibliothèque de
  composants ni de framework CSS.
- Vérifier la version d'une dépendance (`cargo search`, `npm view`) avant de l'ajouter.
- `@tauri-apps/api` et `@tauri-apps/cli` restent sur la même mineure que la crate `tauri`
  (actuellement 2.12, voir docs/ARCHITECTURE.md).
- Toute commande Tauri qui touche au disque, au réseau ou à la base est `async`.
- Rust : `cargo fmt`, `cargo clippy -- -D warnings`, `cargo test`.
- UI : `pnpm check` (svelte-check), `pnpm test`.

## Commandes

- Dev (UI + app, rechargement à chaud) : `pnpm tauri dev`
- Aperçu de l'interface seule dans un navigateur (données fictives, `ui/src/lib/devMock.ts`) :
  `pnpm dev` puis http://localhost:5173. Ajouter au mock toute nouvelle commande Tauri.
- Build installateur NSIS signé : `powershell -File scripts\release.ps1` → `src-tauri/target/release/bundle/nsis/`
- Tests Rust : `cd src-tauri && cargo test` ; lint : `cargo clippy --all-targets -- -D warnings`
  Tests nécessitant une sortie audio ou FFmpeg : `cargo test -- --ignored --test-threads=1`
  (un seul moteur audio à la fois : deux ouvertures simultanées de la carte son échouent)
- UI : `pnpm check` (svelte-check), `pnpm test` (vitest, fichiers `ui/src/**/*.test.ts`)
- Mode immersif (3 zones, plein écran) : F11 ; l'ouvrir ou le quitter ne doit jamais envoyer de
  commande au lecteur. Il n'a pas de réglage de volume, sauf dans celui du thème Futuriste
  (décision du propriétaire, 8 décembre 2026) : cet univers (`orbital`) a son propre écran,
  `ImmersiveHolo.svelte`, qui réutilise les commandes, les listes, les paroles et le visualiseur
  existants ; il ne contient aucune logique de lecture. Les autres thèmes gardent l'écran commun.
- Clic droit : jamais le menu de la WebView (`quietNativeMenu`, sauf dans les champs de saisie).
  Toute liste de morceaux passe par `TrackMenu.svelte` : elle lui fournit `find`, qui dit quelle
  ligne est sous le pointeur ; ne pas écrire un autre menu de morceau. Une carte qui vaut pour
  plusieurs morceaux (album, artiste, genre) lui rend un `GroupEntry`.
- Téléchargements : le fichier arrive directement dans le dossier choisi (`Artiste - Titre.ext`),
  sans sous-dossier, jamais par-dessus un fichier existant.
- Studio (`studio.rs`, `views/Studio.svelte`) : filme le mode plein écran existant, jamais une copie ; ne rien
  dessiner dans la fenêtre pendant la capture (l'état passe par la barre des tâches). Le son vient du fichier,
  calé sur les états du moteur ; `studio::observe` ne doit jamais attendre (fil audio). Publication YouTube /
  TikTok : phase 3, API officielles et accord explicite avant chaque envoi.
- Pont avec MyVibes Studio (`bridge.rs`, `ui/src/lib/bridge.svelte.ts`, protocole `docs/PONT_STUDIO.md`) :
  tube nommé local réservé au compte Windows, aucune méthode qui expose la base ou un chemin hors session.
  Toute nouvelle méthode s'ajoute au protocole (et à ses tests) ; un changement incompatible monte `PROTOCOL`.
  `bridge::observe` ne doit jamais attendre (fil audio). Le Studio intégré ne sera retiré qu'après validation.
- Visualiseurs : `ui/src/lib/viz` ne dessine que les mesures envoyées par Rust (`player://analysis`) ;
  aucun mouvement sans mesure. Nouveau réglage obscur = entrée dans `ui/src/lib/help/texts.ts`
  (trois niveaux, aucun chiffre de performance non mesuré) et `<Help id=… />` à côté.
- Scènes téléchargées : l'interface demande une scène par identifiant, jamais par adresse ; toute
  nouvelle source passe par `scenes::allowed_url` et ses conditions d'utilisation sont notées dans
  `docs/SCENES_LICENCES.md`. Pexels est exclu (son API interdit l'usage en fond d'écran).
- Univers d'un thème : champ `look` de `theme.json`, valeurs de la liste blanche `themes::LOOK`
  (miroir : `ui/src/lib/universe.ts`). Un thème ne transporte ni CSS ni script ; un nouveau matériau
  ou style de lecteur s'écrit dans l'app (`tokens/materials.css`, variantes `data-player` / `data-mini`).
- Composition d'un thème : `look.universe` (14 valeurs), posé en `data-universe` ; tout vit dans
  `ui/src/lib/tokens/universes.css` (jetons, règles `.u-*`, un bloc par univers). Longueurs en
  multiples de `--u` ; la grille se déclare sur `.u-zones` ; une zone sans panneau prend
  `--surface-quiet` ; ce qui tourne suit `--p` (position rapportée par Rust). Les miniatures de
  Réglages › Apparence (`ThemePreview.svelte`) réutilisent ces mêmes règles : ne pas les redessiner
  à part. Voir docs/ARCHITECTURE.md › « Composition par univers ».
- Thème par défaut : `DEFAULT_THEME` (`appearance.svelte.ts`, aujourd'hui `sable`), appliqué seulement
  quand `theme.active` est absent ; un thème choisi par l'utilisateur n'est jamais remplacé.
- Pochettes générées : quand un morceau n'a pas d'image ou que son fichier est illisible, `Cover.svelte`
  dessine `GenCover.svelte` (calcul pur dans `genCover.ts`, compositions dans `tokens/gencover.css`,
  dégradés statiques, ni animation ni flou). Graine `coverSeed` : le nom de l'album seul quand il est
  connu (ses morceaux et sa carte partagent la pochette, quel que soit l'artiste de chaque morceau), sinon
  artiste et titre. Décoratives (`aria-hidden`), jamais écrites dans un fichier ni dans la base. Couleurs
  `--art-1` … `--art-6` (tirées du thème, palette propre à Sable). Tout appelant de `<Cover>` lui passe
  `{...coverArt(morceau)}` (graine et nom d'où vient le mot, toujours ensemble), ou `seed` et `title`
  pour une carte qui n'est pas un morceau. Réglage `covers.generated` (Réglages › Apparence, actif par
  défaut, relu par le mini-lecteur sur `appearance://changed`).
- Matériaux de verre : trois niveaux (léger / standard / profond = `glass-light`, `glass`,
  `glass-deep`), valeurs de la liste blanche `themes::LOOK`, miroir dans `ui/src/lib/universe.ts`.
- `backdrop-filter` interdit sur toute surface de plus de 400 px. Ces panneaux portent
  `use:frosted` (`ui/src/lib/frost.svelte.ts`) : une seule copie réduite et floutée de
  l'arrière-plan (`Background.svelte`, 160 px de large) est affichée derrière eux, découpée à
  leurs contours. Ne jamais dupliquer la vidéo ou le canevas d'arrière-plan dans un panneau.
  Menus, infobulles et notifications (moins de 400 px) gardent `backdrop-filter`.
- Chaque matériau fournit `--on-glass` / `--on-glass-dim` ; l'opacité des panneaux ne descend
  jamais sous `--glass-floor`, calculé pour que ce texte passe AA quel que soit le fond
  (`ui/src/lib/glass.ts`, règle 8).
- Tout changement de matériau se mesure avec Ctrl+Maj+M sur la machine de référence ; pas de
  chiffre annoncé sans relevé.
- Repli automatique vers `standard` si le GPU est intégré et le fond animé
  (`universe.ts` › `effectiveMaterial`).
- Normalisation du volume (`loudness.rs`) et complétion en ligne (`enrich.rs`) : mesure de sonie
  (EBU R128) et récupération d'album, d'année ou de pochette uniquement dans des fils Rust en
  arrière-plan, jamais dans une commande ni sur le fil audio (qui lit la table `Gains` en mémoire,
  pas SQLite) ; valeurs stockées dans `myvibes.db`, jamais écrites dans les fichiers audio, qui ne
  sont ni modifiés, ni déplacés, ni renommés ; une sonie ou un gain n'est affiché que s'il a été
  mesuré (règles 1, 2, 5 et 7). Un morceau non mesuré est lu tel quel : pas de gain par défaut.
- La complétion en ligne est désactivée par défaut (elle envoie artiste et titre à MusicBrainz),
  ne remplit que des champs vides de morceaux non corrigés par l'utilisateur, ne retient un
  résultat que si titre, artiste et durée concordent, et l'album quand le fichier en nomme un
  (`enrich::choose`), et note ce qu'elle a
  rempli pour pouvoir le retirer. Toute nouvelle adresse passe par `enrich::cover_url_allowed`.
- Nettoyage (`library/cleanup.rs`, Réglages › Nettoyage) : un seul lecteur de tags (`scan::read_meta`)
  et un seul détecteur de doublons (`cleanup::group`) ; ne pas en écrire d'autres. Un titre n'est
  jamais deviné : proposition tirée des tags du fichier, ou saisie de l'utilisateur. Toute correction
  garde l'ancienne valeur dans `title_fixes` (annulable). Un fichier ne quitte son dossier que coché
  par l'utilisateur, confirmé, et par la corbeille Windows (`cleanup::recycle`) ; son morceau reste
  en base, marqué `missing`. Empreintes de fichiers : en tâche de fond, hors du verrou de la base.
- Typographie de l'utilisateur : variables CSS posées sur `<body>` par `typo.svelte.ts` (jamais sur
  `<html>`, réservé aux jetons du thème). Un nom de police passe toujours par `validFontName`.
- Réglages : un écran par onglet (`ui/src/lib/settingsNav.ts`). Un nouveau réglage que l'on doit
  pouvoir trouver par son nom s'ajoute à `ENTRIES` ; sa cible (`target`) est l'`id` écrit en dur
  du contrôle (un test le vérifie).
- Fenêtres secondaires : créées côté Rust sous verrou (voir `open_mini`), jamais par
  `new WebviewWindow` depuis l'interface.
- Listes déroulantes : `ui/Select.svelte` (jamais de `<select>` natif, son menu ignore le thème).
- Mesures dans l'app : Ctrl+Maj+M (processeur et mémoire de Myvibes et de ses processus
  WebView2, images/s de l'interface et de l'arrière-plan) : à relever sur la machine de référence.
- Données de l'app : `%APPDATA%\app.myvibes.desktop` (ou `data\` à côté de l'exe si
  `portable.flag` y est présent). Base : `myvibes.db`, logs : `%LOCALAPPDATA%\app.myvibes.desktop\logs`.

## Mises à jour signées

- `tauri-plugin-updater` 2.14 (reste compatible avec tauri 2.12). Clé publique dans
  `src-tauri/tauri.conf.json` (`plugins.updater.pubkey`) ; **clé privée hors du dépôt** :
  `%USERPROFILE%\.tauri\myvibes.key`. Perdue = plus aucune mise à jour possible pour les
  installations existantes : la sauvegarder. Ne jamais la commiter ni l'afficher.
- Publier une version : monter `version` dans `src-tauri/tauri.conf.json` (et `Cargo.toml`,
  `package.json`), fusionner sur main, puis laisser GitHub construire :
  `gh workflow run release.yml -f notes="…"` (`.github/workflows/release.yml`, secret de dépôt
  `TAURI_SIGNING_PRIVATE_KEY`, installateur signé + `latest.json` + release `v<version>`).
  En local, même résultat : `powershell -File scripts\release.ps1 -Notes "…" -Publish`.
- L'app lit `https://github.com/Leloucher95/myvibes/releases/latest/download/latest.json`
  (le dépôt est public : le lien est accessible sans compte).
- Contrôle automatique une fois par jour (jamais en édition portable), bouton dans
  Réglages › À propos ; l'installation passe par l'installateur NSIS en mode passif.
- `pnpm tauri build` seul exige `TAURI_SIGNING_PRIVATE_KEY` (artefacts de mise à jour
  activés) : passer par `scripts\release.ps1`.

## Design de l'interface : skill « impeccable »

[Impeccable](https://github.com/pbakaus/impeccable) (Paul Bakaus, Apache-2.0) donne à
Claude Code un vocabulaire de design et des revues d'interface. À utiliser pour tout
travail visuel sur `ui/`.

**Installation** (une fois, Node ≥ 18.19), depuis la racine du dépôt :

- `npx impeccable install` → choisir « projet », accepter le hook de design, puis
  recharger Claude Code. Mise à jour : `npx impeccable update`.
- Ou dans Claude Code : `/plugin marketplace add pbakaus/impeccable`, puis `/plugin` →
  Discover → Impeccable.

**Première utilisation** : `/impeccable init` (écrit `PRODUCT.md`), puis
`/impeccable document` (écrit `DESIGN.md` à partir de l'existant : il doit décrire
`ui/src/lib/tokens`, pas inventer un autre système).

**Usage courant** : `/impeccable <commande> <cible>`, par exemple
`/impeccable critique la vue Téléchargements`, `/impeccable audit PlayerBar`,
`/impeccable polish la bibliothèque`, `/impeccable animate les lignes de titres`.
`/impeccable` seul liste les commandes (critique, audit, polish, harden, clarify,
animate, layout, typeset, onboard…). Détecteur hors Claude : `npx impeccable detect ui/src`.

Ses propositions restent soumises aux règles ci-dessus : styles via les tokens
uniquement (règle 4), bits-ui et pas de framework CSS, contraste AA et clavier (règle 8),
fluidité sur le HP 250 G7 (éviter `overdrive` : shaders, physique lourde).
