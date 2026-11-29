============================================================
  SOURCES ÉTENDUES - extension du téléchargeur
============================================================

CE QUE C'EST
------------
Une EXTENSION. Votre téléchargeur (telechargeur-complet.bat + Immersion.ps1) reste
strictement inchangé dans son fonctionnement. Le nouveau module Sources_Etendues.ps1
interroge des sources supplémentaires EN PLUS du moteur existant, rassemble tous les
résultats dans un seul écran, et ne propose un téléchargement que lorsqu'il est
réellement autorisé, en passant par le mécanisme de téléchargement EXISTANT.

LANCEMENT
---------
Méthode 1 : double-cliquez sur Recherche_etendue.bat
Méthode 2 : telechargeur-complet.bat > interface immersive > "8  Mode classique"
            > "6  Recherche étendue  [nouvelles sources]"
Les fichiers à garder ensemble : telechargeur-complet.bat, Immersion.ps1,
Sources_Etendues.ps1, Recherche_etendue.bat.
Prérequis : avoir lancé au moins une fois telechargeur-complet.bat (il installe
yt-dlp et FFmpeg dans Telechargeur_Data\bin, que le module réutilise).

UTILISATION
-----------
1. "Recherche étendue" : saisissez  Artiste - Titre  (ou un artiste seul).
2. Le moteur existant est interrogé normalement, puis les nouvelles sources.
3. Tous les résultats apparaissent dans un seul espace, avec : plateforme d'origine,
   type, action possible, durée, métadonnées, et le LIEN DIRECT (panneau du bas).
Touches : flèches / PgUp / PgDn, Entrée = action, A = analyser les flux,
          C = copier le lien, F = filtrer par plateforme, S = état des sources,
          Échap = retour.

CE QUE FAIT CHAQUE SOURCE (honnêtement)
---------------------------------------
Moteur existant (YouTube, SoundCloud)  Recherche habituelle, formats vérifiés par
                                       analyse de flux. Téléchargement : moteur existant.
Apple Music                            API publique officielle iTunes Search : titres,
                                       albums, durée, lien officiel. Streaming : page
                                       officielle uniquement.
YouTube - variantes                    8D Audio, Dolby Atmos, Spatial Audio, FLAC, Hi-Res,
                                       Full Album... via yt-dlp. Mode "approfondie" :
                                       toutes les variantes (8D Music, 8D Bass Boosted,
                                       8D Surround, Lossless, WAV...).
YouTube - 8D Audio Full Album          Votre lien de résultats, filtré par votre recherche.
YouTube - chaîne 8D Tunes              Les 300 dernières vidéos de la chaîne, filtrées.
Bandcamp - 2 albums 8D                 Pistes des albums, filtrées par votre recherche.
TIDAL, Amazon Music, Spotify, Qobuz,   LIENS uniquement : ces services n'ont pas de
Bandcamp (recherche)                   recherche publique sans compte (TIDAL, Amazon) ou
                                       l'interdisent (Bandcamp : accès automatisé refusé).
                                       Le lien s'ouvre dans VOTRE navigateur. Pour TIDAL,
                                       Amazon et Qobuz, il s'agit d'une recherche web
                                       limitée au site (duckduckgo, opérateur site:).
Références                             TIDAL Dolby Atmos, Spotify 8D Tunes, Qobuz artiste
                                       et album : pages officielles, listées en fin de
                                       tableau.

TÉLÉCHARGEMENT : CE QUI EST PROPOSÉ OU NON
------------------------------------------
- Résultats YouTube / SoundCloud : Entrée lance le moteur existant (inchangé). Le script
  ne peut pas vérifier que le téléchargement est autorisé : c'est votre responsabilité.
- Bandcamp : écoute seule par défaut. Si la touche A montre des formats offerts par
  l'artiste (FLAC, MP3 V0...), le téléchargement gratuit est alors proposé. Sinon :
  page officielle (achat).
- Apple Music, TIDAL, Amazon Music, Spotify, Qobuz : page officielle uniquement.
  Aucun DRM, abonnement, authentification ou limite n'est contourné. Aucun résultat de
  streaming n'est transformé en faux lien de téléchargement.

8D, DOLBY ATMOS, HI-RES : CE QUI EST VÉRIFIÉ
--------------------------------------------
- Une mention dans un titre ("8D Audio", "Dolby Atmos", "FLAC"...) est affichée comme
  "mention, non vérifiée". Un titre n'est jamais une preuve.
- Seule la touche A (ou le moteur existant) lit les flux réels via yt-dlp et affiche
  leur format. Après un téléchargement, le moteur existant affiche le format réel lu
  par FFprobe.
- Les services de streaming n'exposent pas ces informations via une API publique :
  "non vérifiable".
- Les versions "8D" sont des effets ajoutés par des tiers sur du stéréo, souvent sans
  l'accord des ayants droit. Les albums Bandcamp fournis sont des oeuvres originales
  vendues par un label (licence "all rights reserved"), pas des versions 8D de titres
  connus.

FUSION DES RÉSULTATS
--------------------
Seuls les doublons EXACTS sont fusionnés (même lien, ou même plateforme + titre +
artiste + durée). Les versions différentes d'une même chanson sont toutes conservées.
Une source en panne est signalée (touche S) sans bloquer les autres.

FICHIERS CRÉÉS PAR LE MODULE (dans Telechargeur_Data\Config)
------------------------------------------------------------
sources_etendues.json                 Configuration : sources, variantes, pays Apple,
                                      cache. Modifiable à la main.
cache_sources_etendues.json           Cache des recherches (6 h par défaut).
historique_recherches_etendues.jsonl  Historique des recherches étendues.
Les fichiers du moteur existant (reglages.json, historique.jsonl) ne sont pas touchés.

CONFIGURATION (sources_etendues.json)
-------------------------------------
enabled              true/false par source (aussi via le menu "Sources").
appleCountry         Catalogue Apple Music : fr, us, gb, de, ca, be, ch.
cacheHours           Durée du cache en heures (0 = sans cache).
deepSearch           Recherche approfondie (plus de variantes, plus lent).
variantsDefault/Deep Variantes de recherche. Préfixe "artist:" = appliquée à l'artiste seul.
Pour réinitialiser : supprimez le fichier, il sera recréé.

LIMITES CONNUES
---------------
- Les connecteurs réseau n'ont pas pu être testés en conditions réelles ici (voir
  RAPPORT_VERIFICATION.txt) : testez d'abord quelques recherches.
- Le menu classique affiche toujours "Votre choix [1-5]" : l'option 6 fonctionne, mais
  modifier ce texte aurait exigé de changer une ligne existante.
- L'interface immersive (menu principal PowerShell) n'a pas d'entrée dédiée : l'ajouter
  aurait exigé de modifier ou renuméroter ses options. Utilisez Recherche_etendue.bat.
- Ne téléchargez que des contenus dont vous avez le droit de copier.

RESTAURATION
------------
Les originaux sont dans Sauvegarde_Originaux (empreintes dans SHA256SUMS.txt).
Pour revenir en arrière : remplacez telechargeur-complet.bat par
telechargeur-complet.bat.ORIGINAL (renommé) et supprimez les 3 nouveaux fichiers.
