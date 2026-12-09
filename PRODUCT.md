# Product

<!-- impeccable:product-schema 1 -->

## Platform

web

(Interface web dans une WebView2, Tauri 2 sur Windows 10/11 : fenêtre principale, mini-lecteur, mode immersif F11.)

## Users

Une personne qui écoute sa propre collection de musique sur son PC Windows, le plus souvent **en fond, pendant qu'elle travaille** (réponse du propriétaire, 9 décembre 2026). Elle veut retrouver un titre ou relancer une ambiance en quelques secondes, puis oublier l'application. Elle s'installe parfois pour une écoute attentive (paroles, visualiseur, plein écran) et entretient de temps en temps sa bibliothèque (nettoyage, téléchargements, corrections).

## Product Purpose

Myvibes réunit un lecteur local complet, une bibliothèque intelligente, le téléchargement depuis des sources autorisées et une personnalisation poussée (thèmes, univers, fonds, visualiseur), sans jamais couper la musique ni ralentir le PC. Réussite : la musique tourne sans interruption, l'application reste légère sur un i3 avec carte graphique intégrée, et l'utilisateur la sent à lui.

## Positioning

Un lecteur de **sa** musique, hors ligne, sans compte ni abonnement, qui ne ment pas sur le son : aucune étiquette Dolby Atmos, Hi-Res ou spatial sans preuve lue dans le flux, aucune sonie affichée sans mesure, aucun visualiseur qui bouge sans mesure envoyée par le moteur audio.

## Operating Context

- Machine de référence : HP 250 G7 (i3-8130U, Intel UHD 620, 12 Go). Tout effet visuel doit y rester fluide.
- Fenêtre partagée avec d'autres applications pendant le travail ; touches multimédia, boutons de la barre des tâches, mini-lecteur.
- Mode immersif plein écran (F11) qui n'envoie jamais de commande au lecteur.
- Données dans `%APPDATA%\app.myvibes.desktop` (ou à côté de l'exe en édition portable).

## Capabilities and Constraints

- Lecture de 7 formats, file d'attente, aléatoire, répétition, égaliseur, normalisation du volume (mesurée), paroles synchronisées, visualiseur réel.
- Bibliothèque : scan incrémental, recherche, playlists, playlists intelligentes, favoris, historique, menu de morceau unique, complétion MusicBrainz (désactivée par défaut), nettoyage (titres génériques, doublons, corbeille Windows).
- Téléchargements : file d'attente, profils de qualité, seuil minimal ; YouTube autorisé avec avertissement avant le premier téléchargement ; jamais de cookies, de compte ni de contournement.
- Thèmes = données (JSON validé, aucun CSS ni script) ; 13 univers de composition ; matériaux de verre à trois niveaux ; `backdrop-filter` interdit sur les surfaces de plus de 400 px.
- Mises à jour signées, édition portable.

## Brand Commitments

- Nom : **Myvibes**. Interface entièrement en français.
- Thème par défaut à venir : **Sable**, inspiré du canevas Ondify du propriétaire (anthracite chaud, blanc cassé, accent sable), avec trois traits non négociables : la palette sable, la progression dessinée en onde, les pochettes génératives pour les morceaux qui n'en ont pas. Sable s'ajoute aux 13 univers, il ne les remplace pas.

## Evidence on Hand

- Canevas Ondify (claude.ai, propriétaire) : référence visuelle du thème Sable.
- Canevas « Myvibes · écrans » : écrans Nature et Futuriste déjà dessinés (`docs/product/screens/`).
- Aucune donnée d'usage, aucun chiffre de performance mesuré pour la refonte : ne pas en inventer.

## Product Principles

1. La musique d'abord : rien dans l'interface ne peut l'interrompre ni la ralentir.
2. Discret par défaut : l'application sert l'écoute de fond, elle se fait petite et se retrouve vite.
3. Honnêteté : on n'affiche que ce qui a été lu ou mesuré.
4. À soi : tout se personnalise, sans jamais exiger de compte ni de connexion.
5. Léger : chaque effet se justifie sur la machine de référence.

## Accessibility & Inclusion

Tout est utilisable au clavier, focus visible, contraste AA (texte sur verre compris), respect de la réduction des animations.
