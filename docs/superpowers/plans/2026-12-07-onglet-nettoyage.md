# Onglet « Nettoyage » (Réglages) — conception et plan

Date : 2026-12-07. Branche : `feat/cleanup-tab`. Méthode : TDD (test rouge avant le code).

## But

Nettoyer la bibliothèque locale sans jamais deviner ni détruire : repérer les titres génériques
(« AUD »…) et les doublons, toujours montrer un aperçu, laisser le choix, pouvoir revenir en arrière.

## Décisions du propriétaire (2026-12-07)

1. **Suppression d'un doublon** : le fichier part dans la **corbeille Windows** (restauration depuis
   Windows, puis « Analyser maintenant »).
2. **Renommage** : ce lot corrige **le titre affiché** (base `myvibes.db`) seulement. Aucun fichier
   n'est renommé. Le renommage sur disque sera un lot à part.
3. Les titres à repérer sont affichés **exactement « AUD »** ; la détection couvre aussi les formes
   voisines (ci-dessous).

## Approches écartées

- *Corbeille propre à Myvibes* (dossier `.myvibes-corbeille`, restauration en un clic) : proposée,
  non retenue par le propriétaire.
- *Deuxième lecteur de tags / deuxième détecteur* : interdit ; on réutilise `scan::read_meta`,
  `scan::fold` et le regroupement de `library_duplicates`.
- *Empreinte de toute la bibliothèque, gardée en base* : inutile ; seuls les candidats sont lus.

## Comportement

### Titres génériques

- **Générique** = titre qui, sans casse ni accents, chiffres, séparateurs et « WA », se réduit à rien
  ou à l'un de : `aud`, `audio`, `track`, `piste`, `titre`, `sans titre`, `untitled`, `unknown`,
  `inconnu`, `new recording`. Exemples : « AUD », « AUD-20240131-WA0007 », « Track 01 », « 03 ».
- Pour chaque morceau générique (non manquant), les tags du fichier sont relus (`read_meta`, sans le
  repli sur le nom de fichier) :
  - tag titre présent et non générique → **proposition** avant/après (titre ; artiste et album du
    fichier s'ils existent, sinon inchangés) ;
  - sinon → **« à corriger »** : un champ de saisie vide. Rien n'est inventé ; une ligne sans saisie
    n'est pas modifiée.
- L'aperçu liste toutes les lignes avec une case à cocher ; « Appliquer » ne touche que les lignes
  cochées. Le serveur recalcule lui-même la proposition tirée des tags (il ne fait pas confiance au
  texte de l'interface) ; un titre saisi à la main marque le morceau `edited = 1`, comme
  `library_update_track`.
- **Réversible** : avant d'écrire, les anciennes valeurs (titre, artiste, album, `edited`) sont
  gardées dans la table `title_fixes` (migration 5). « Annuler les corrections (N) » les remet et
  vide la table. Les fichiers ne sont jamais touchés.

### Doublons

- Candidats = groupes existants (même artiste et titre, durées à moins de 2 s) **et** fichiers de
  même taille. Seuls ces candidats reçoivent une empreinte SHA-256 du fichier entier, dans une tâche
  de fond (`spawn_blocking`, verrou de la base relâché pendant la lecture, progression
  `cleanup://progress`).
- Un groupe réunit les morceaux liés par les métadonnées ou par une empreinte égale. Dans un groupe,
  les fichiers de même empreinte portent **« copie identique »** ; les autres **« version
  différente »** (codec, débit, durée affichés pour choisir).
- Rien n'est coché d'avance. L'interface refuse de cocher tous les fichiers d'un groupe (il en
  reste toujours un). Jamais de suppression sur la seule base d'un titre identique : c'est
  l'utilisateur qui coche, puis confirme dans une fenêtre qui liste les fichiers.
- **Suppression** : corbeille Windows (`SHFileOperationW`, `FOF_ALLOWUNDO`, déjà dans la crate
  `windows`). Refusée si le disque n'est pas un disque fixe (pas de corbeille) ; si Windows ne peut
  pas recycler, c'est Windows qui demande (`FOF_WANTNUKEWARNING`), jamais une suppression muette.
  Le morceau reste en base, marqué `missing = 1` : playlists, favoris et historique sont conservés
  et reviennent au scan suivant si le fichier est restauré.

### Interface

- Nouvel onglet `cleanup` « Nettoyage » dans `settingsNav.ts` (`TABS`, `ENTRIES` : « Repérer les
  titres génériques » → `cleanup-titles`, « Rechercher les doublons » → `cleanup-dupes`).
- `CleanupSettings.svelte` ; logique pure dans `cleanup.ts` (testée par vitest). Listes de morceaux
  avec `TrackMenu.svelte`, style par jetons, tout au clavier, textes en français.
- Le bouton « Rechercher les doublons » et sa fenêtre quittent l'onglet Bibliothèque ; la commande
  `library_duplicates` est remplacée (un seul détecteur).
- Nouvelles commandes ajoutées à `devMock.ts`.

## Hors périmètre (nommé, non fait)

Renommage de fichiers sur disque ; recherche de titres en ligne ; écriture de tags dans les
fichiers ; cache des empreintes ; liste « envoyés à la corbeille » dans Myvibes (la corbeille
Windows la tient).

## Étapes (chacune : test rouge → code → vert)

1. `db.rs` : migration 5 `title_fixes` + test « une base v4 garde tout ».
2. `library/cleanup.rs` : `is_generic` (tests de cas).
3. `cleanup.rs` : `propose` (tags fiables / absents / douteux), sur les fichiers de `tests/fixtures`.
4. `cleanup.rs` : `apply_titles` + `undo_titles` (base en mémoire).
5. `cleanup.rs` : `duplicate_groups` (identique / version, fichiers de même taille sans même titre),
   en réutilisant le regroupement existant.
6. `cleanup.rs` : `recycle` + `trash` (refus hors disque fixe, `missing = 1`) ; le test qui envoie
   un vrai fichier à la corbeille est `#[ignore]`.
7. Commandes Tauri `cleanup_*`, retrait de `library_duplicates`, `lib.rs`.
8. UI : `settingsNav` (test des onze onglets), `cleanup.ts` + tests, `CleanupSettings.svelte`,
   `devMock.ts`, retrait de l'ancienne fenêtre.
9. `docs/ARCHITECTURE.md` et `CLAUDE.md` : une entrée « Nettoyage ».
10. `cargo fmt`, `clippy -D warnings`, `cargo test`, `pnpm check`, `pnpm test` ; app réelle sur un
    dossier portable isolé (build debug + `portable.flag`), jamais sur la bibliothèque du propriétaire.
