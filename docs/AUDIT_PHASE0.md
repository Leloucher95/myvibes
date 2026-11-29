# Phase 0 — Audit du téléchargeur d'origine

29 novembre 2026. Fichiers audités : `legacy/telechargeur-complet.bat` (714 lignes),
`legacy/Immersion.ps1` (1718), `legacy/Sources_Etendues.ps1` (1021).

## 1. Tests exécutés

Machine : Windows 11, **Windows PowerShell 5.1.26100** (celui des utilisateurs).

| Test | Résultat |
|---|---|
| `Immersion.ps1 -SelfTest` sans FFmpeg | 40/40 (10 tests de vérification ignorés) |
| `Immersion.ps1 -SelfTest -FfDir <ffmpeg winget>` | **50/50** |
| `Sources_Etendues.ps1 -SelfTest` | **40/40** |

Conséquence : les doutes du `RAPPORT_VERIFICATION.txt` sur PowerShell 5.1 sont levés pour
la logique testée.

**Non vérifié** : exécution du `.bat` (menu interactif + installation de binaires), et tout
téléchargement réseau réel (YouTube, SoundCloud, API iTunes). À faire en phase 4 avec des
contenus dont le téléchargement est autorisé.

## 2. Ce que fait le moteur (à porter en Rust)

Pipeline `Invoke-Pipeline` (Immersion.ps1:1188) :

1. **Recherche** — `Find-Candidates` (556) : `yt-dlp --flat-playlist --dump-single-json`
   sur `ytsearchN:` et `scsearchN:` ; en mode Immersion, deux requêtes en plus
   (« Dolby Atmos spatial audio », « 8D audio binaural »). 3 processus en parallèle max,
   timeout 90 s.
2. **Filtrage** — `Select-Candidates` (591) : pertinence = part des mots de la requête
   présents dans titre + chaîne (seuil 0,6 ; bonus « - Topic » et « official audio ») ;
   exclusion live/cover/karaoké/remix/sped up… sauf si la requête les demande ;
   durée 20 s – 15 min ; dédoublonnage par titre normalisé + mentions + durée/2.
3. **Analyse des flux** — `Get-Versions` (663) : `yt-dlp --skip-download --dump-single-json`
   par candidat ; `Get-FormatClass` (440) classe chaque flux audio d'après
   `acodec`, `audio_channels`, `abr`, `asr` (jamais d'après le titre). Flux DRC exclus.
4. **Sélection** — `Resolve-Version` (700) + `Select-BestVersions` (727). Score :
   - Immersion : `spatial × 1e6 + qualité × 1e4 + qscore × 10 + pertinence`
     (spatial : 9 E-AC-3/AC-4/TrueHD ≥ 6 canaux, 8 MPEG-H, 7 DTS, 6 multicanal,
     5 « 8D déclaré » si autorisé) ;
   - autres modes : stéréo de préférence, `qualité × 1e4 + qscore × 10 + pertinence`
     (qualité : 4 lossless > 48 kHz, 3 lossless, 2 lossy ≥ 96 kbps, 1 MP3 ou < 96 kbps).
5. **Téléchargement** — `Invoke-Download` (839) : `-f <format_id> -x --audio-format best`
   (flux conservé, pas de réencodage), pochette + métadonnées, progression via
   `--progress-template` (`@PRG|…`), dossier temporaire par tâche.
6. **Vérification** — `Get-Probe` (886, ffprobe JSON) + `Test-Decode` (960,
   `ffmpeg -xerror -err_detect +crccheck+bitstream+buffer -f null`). Fichier corrompu =
   refusé. `Get-TrueFormat` (922) produit l'étiquette finale : **Atmos seulement si le
   profil ffprobe contient « Atmos »**, Hi-Res si > 48 kHz ou > 16 bits.
7. **Rangement** — `Move-ToLibrary` (971) : `Musique\Artiste\Album\NN - Titre.ext`,
   noms Windows sûrs, collisions → `[format]` puis `(2)`, chemin ≤ 240 caractères.
8. **Historique** — `historique.jsonl` ; `Find-InLibrary` évite de retélécharger un titre
   déjà présent en qualité égale ou meilleure.

Ces 8 étapes et leurs règles sont **la spécification de `src-tauri/src/downloads`**.
Les 90 auto-tests sont convertis en tests Rust (mêmes entrées, mêmes attentes).

Dépendances : `yt-dlp.exe`, `ffmpeg.exe`, `ffprobe.exe`, Deno optionnel
(`--js-runtimes deno`, recommandé par yt-dlp pour YouTube).

## 3. Écarts avec le cahier des charges

| Exigence du cahier | État actuel | À faire dans Myvibes |
|---|---|---|
| §5.5–6 Seuil minimal : rien sous le seuil n'est téléchargé | **Absent.** Si aucune version n'est éligible, `Select-BestVersions` reprend toutes les versions (ligne 731) | Ajouter le seuil (codec/qualité/canaux min.) ; sous le seuil → rien |
| §5.7 Démarrage automatique si admissible | Confirmation demandée (réglage `Confirm`) | Garder en option, défaut = automatique |
| §5 Centre de téléchargement (file, simultanés, priorité, pause, reprise) | Lot séquentiel uniquement | À construire (tâches tokio + table SQLite) |
| §5 Destination choisie | Fixe : `Telechargeur_Data\Musique` | Dossier de bibliothèque choisi |
| §5 Ajout à la bibliothèque après vérification | Respecté (refus si corrompu) | Conserver |
| §5 Sources autorisant le téléchargement | YouTube / SoundCloud sans distinction de licence | Voir §5 ci-dessous |
| Honnêteté des formats | Respectée par le moteur | **Sauf mode classique, voir §4** |

## 4. Défauts trouvés

1. **Fausse conversion « FLAC » dans le mode classique** — `telechargeur-complet.bat:252`
   `-x --audio-format flac` réencode un flux lossy (Opus/AAC) en FLAC : fichier plus gros,
   aucune qualité gagnée, et étiqueté « sans perte ». Contraire au §5 du cahier.
   Idem `:246` (MP3 320 k depuis Opus = double compression). **Ne pas porter** ces options.
2. **Fallback sous le seuil** — voir §3 : en lot, une version de mauvaise qualité peut être
   téléchargée sans que l'utilisateur l'ait choisie.
3. **Faux rejet possible sur PC lent** — `Test-Decode` coupe à `min(900 s, durée × 0,6 + 30)` ;
   un timeout est traité comme « fichier corrompu ». Sur l'i3 de référence, un long mix
   peut être refusé à tort. Dans Myvibes : timeout distinct d'une corruption.
4. **8D classé au-dessus du lossless en mode Immersion** (score spatial 5) — choix
   assumé par le README, mais à rendre explicite dans l'UI (réglage déjà présent :
   `Include8D`).
5. **Binaires non vérifiés** — yt-dlp et FFmpeg sont téléchargés en HTTPS depuis les
   sources officielles, sans contrôle d'empreinte ; FFmpeg = build `master-latest` non figé.
   Myvibes : version épinglée + SHA-256 vérifié (yt-dlp publie `SHA2-256SUMS`).
6. **yt-dlp du PATH obsolète** — celui de cette machine (winget) est en 2026.03.17 ;
   le `.bat` préfère son propre `bin\yt-dlp.exe`. Myvibes doit gérer sa propre copie et
   sa mise à jour.
7. **`Find-InLibrary` relit tout l'historique à chaque version** — sans importance ici,
   remplacé par une requête SQLite.
8. **Liens codés en dur dans l'extension** (chaîne @8DTUNES, deux albums Bandcamp,
   pages Qobuz) — préférences personnelles, pas des fonctionnalités : dans Myvibes, ce
   seront des favoris de recherche modifiables, vides par défaut.

Aucun code dangereux trouvé : pas de cookies, pas d'`Invoke-Expression`, pas de contenu
encodé, pas de contournement d'authentification ; les erreurs « connexion requise »,
« restriction d'âge », « membres » sont signalées et jamais contournées.

## 5. Politique des sources

**Décision du propriétaire (29/11/2026)** : YouTube est **activé** comme source de
téléchargement. Myvibes est destiné à un usage personnel ; un avertissement explicite
(responsabilité de l'utilisateur, droits d'auteur, conditions des plateformes) est
affiché avant le premier téléchargement et reste consultable dans les réglages.
Restent interdits sans exception : cookies / connexion à un compte, contenus privés,
réservés aux membres ou soumis à restriction d'âge, DRM, abonnements. Les sources
explicitement téléchargeables (SoundCloud avec téléchargement activé, Bandcamp gratuit,
Internet Archive, Jamendo, licences CC) sont marquées comme telles dans les résultats.
Le mode classique (vidéo MP4) n'est pas repris : hors périmètre d'un lecteur musical.

Contexte de la décision (analyse initiale) :

Le cahier exige « des sources qui autorisent le téléchargement ». Les conditions
d'utilisation de YouTube interdisent le téléchargement hors de leurs propres fonctions,
et l'usage d'un runtime JS (Deno) pour résoudre les protections de YouTube est
précisément la zone que certains ayants droit considèrent comme une mesure technique.
Le moteur actuel ne distingue pas ces cas.

Proposition initiale (non retenue pour YouTube) :
- **Par défaut** : sources dont le contenu est explicitement téléchargeable (SoundCloud
  avec téléchargement activé par l'artiste, Bandcamp gratuit / « name your price »,
  Internet Archive, Jamendo, licences Creative Commons signalées par yt-dlp `license`),
  plus les fichiers de l'utilisateur.
- **YouTube et sources générales** : désactivées par défaut, activables par l'utilisateur
  après un avertissement clair sur sa responsabilité ; aucune aide au contournement
  au-delà de ce que fait yt-dlp lui-même.

## 6. Tests de non-régression pour la phase 4

1. Les 50 + 40 cas des auto-tests, convertis en tests Rust.
2. Fichiers de référence générés par FFmpeg (déjà fait par le self-test) : FLAC sain,
   FLAC corrompu, WAV, Opus, E-AC-3 5.1 sans Atmos → étiquettes et refus attendus.
3. Classement : jeux de `formats` yt-dlp enregistrés (JSON) → version choisie attendue
   par mode, et **aucun** téléchargement sous le seuil.
4. Rangement : noms réservés Windows, chemins > 240 caractères, collisions.
5. Erreurs yt-dlp connues → messages de `Get-FriendlyError` (766).
