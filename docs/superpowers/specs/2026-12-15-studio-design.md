# Studio d'enregistrement — phase 1 (conception)

Approuvée le 15 décembre 2026. Source : cahier des charges « Mode Studio » v1.0 du 13 décembre 2026.

## Intention

Transformer un morceau de la bibliothèque en vidéo intégrale (MP4 H.264 + AAC) qui montre
exactement le mode plein écran existant (thème, fond, visualiseur, paroles), pour la publier
ensuite sans montage. La durée de la vidéo est celle du morceau, sans coupe ni limite.

## Approches considérées

1. **FFmpeg `gfxcapture` sur la fenêtre principale + son relu dans le fichier (retenue).**
   Le FFmpeg que Myvibes installe capture une seule fenêtre par Windows Graphics Capture :
   ni bureau, ni barre des tâches, ni notification, ni curseur (essai réussi sur une fenêtre
   WebView le 15/12/2026). Le son vient du fichier du morceau : aucun écho, aucun doublon.
   Aucun changement du mode plein écran.
2. Capture écrite en Rust (WGC via la crate `windows`) envoyant les images à FFmpeg par un
   tube : même résultat, beaucoup plus de code et une copie CPU de plus. Écartée.
3. Capture de l'écran (`ddagrab`) : capte notifications et barre des tâches. Rendu image par
   image hors temps réel : impossible, les animations de la WebView tournent en temps réel.
   Écartées.

## Décisions

- **Son** : celui du fichier d'origine, ré-encodé en AAC 48 kHz. L'égaliseur, la
  normalisation et le volume de l'utilisateur ne s'appliquent pas à la vidéo.
- **Calage image/son** : FFmpeg horodate chaque image à l'horloge murale
  (`-use_wallclock_as_timestamps`) et annonce l'heure de la première (`start:`). Rust lance la
  lecture une fois la capture en route et déduit l'origine de la lecture des états du moteur
  (heure d'émission − position, médiane). Le son est décalé de l'écart (silence réel,
  `adelay`) puis coupé à la fin de la lecture. Un court instant d'image fixe (l'écran à 0:00)
  précède la première note : 13 ms puis 6 ms relevés le 15/12/2026 sur un PC NVIDIA (NVENC),
  pas encore relevé sur le HP 250 G7.
- **Encodeur** : premier qui fonctionne parmi NVENC, Quick Sync, AMF, Media Foundation, puis
  x264 (essai d'une seconde, mémorisé). Couleurs BT.709.
- **Qualité** : Performance 1280×720 30 i/s, Équilibré 1920×1080 30 i/s, Qualité 1920×1080
  60 i/s, Natif (taille de la fenêtre, 30 i/s). Mise à l'échelle par la capture (GPU).
- **Fin** : fin réelle du morceau → vidéo complète. Pause, saut, changement de morceau,
  sortie du plein écran (Échap, F11), fenêtre réduite ou bouton Arrêter → fichier finalisé et
  marqué « incomplet ». Erreur FFmpeg → message clair, la capture brute (MKV) est gardée si
  l'assemblage échoue.
- **Fichiers** : `Artiste - Titre.mp4` dans le dossier choisi (par défaut `Vidéos\Myvibes`),
  jamais par-dessus un fichier existant (`(2)`, `(3)`…). Capture intermédiaire en MKV dans le
  même dossier, supprimée après assemblage. Espace disque vérifié avant de commencer.
- **Lecture** : répétition coupée pendant l'enregistrement ; file d'attente, position et
  répétition remises en place ensuite, en pause.
- **Pendant l'enregistrement** : progression sur le bouton de la barre des tâches (hors de la
  vidéo) ; notifications de l'app masquées ; un voile transparent bloque la souris
  (aucun survol filmé) ; le curseur n'est pas capturé.
- **Avant** : compte à rebours facultatif (3 s) dans l'écran Studio, puis plein écran, puis
  1,5 s pour que polices, pochette et paroles soient chargées, puis capture.

## Interface (écran « Studio », navigation principale)

Recherche d'un morceau (ou « Morceau en cours »), carte pochette/titre/artiste/durée, thème
actif et bouton « Aperçu plein écran », qualité, dossier, compte à rebours, bouton
« Enregistrer la vidéo », état (préparation, enregistrement, finalisation, terminé, erreur)
avec progression, puis résultat : ouvrir la vidéo, ouvrir le dossier, recommencer. FFmpeg
absent : bouton d'installation (le même que Téléchargements).

## Hors phase 1

Tirage au hasard, suggestion de thème, historique, format portrait 9:16 (il faut une fenêtre
en hauteur), traitement par lots, publication YouTube/TikTok.

## Limites connues

- L'enregistrement dure le temps réel du morceau ; la fenêtre doit rester visible (réduite,
  la WebView ne dessine plus : l'enregistrement s'arrête, marqué incomplet).
- Charge processeur et images/s sur le HP 250 G7 non mesurées.
