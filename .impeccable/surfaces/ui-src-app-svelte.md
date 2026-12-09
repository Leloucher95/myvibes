---
version: 1
slug: "ui-src-app-svelte"
primary_target: "ui/src/App.svelte"
related_targets: []
---

# Surface : application Myvibes, thème Sable (refonte)

Mode : Operate. Visiteur : quelqu'un qui écoute sa musique en fond pendant qu'il travaille. Tâche première : relancer ou changer la musique en quelques secondes, puis rendre l'écran au travail.

Portée : nouveau thème par défaut **Sable** + nouvelle structure de fenêtre (rail, contenu, colonne d'écoute), en option à part ; les 13 univers restent disponibles. Prototype dans le canevas « Myvibes · écrans », page Sable (`docs/product/screens/`).

## Direction contract

THESIS : le lecteur est une colonne, pas une barre. La colonne « À l'écoute » vit à droite de la fenêtre ; quand on rétrécit Myvibes contre le bord de l'écran, elle devient toute la fenêtre (le Ruban), puis une pastille. On refuse le tableau de bord de streaming : grille de cartes au centre, barre de lecture en bas.

OWN-WORLD : anthracite #121212, blanc cassé #EDEBE6, gris chauds #B8B5AF / #8A8884, un seul accent sable #D4B48C réservé à ce qui est joué (onde, morceau en cours). Manrope 400/500/600, chiffres tabulaires. Pochettes génératives (arcs, disque sur horizon, lune, mot géant, bande diagonale, aurore) quand un morceau n'a pas d'image. Verre fumé seulement sur la colonne d'écoute et les menus.

STORY : on ouvre, on voit ce qui joue et ce qui suit sans chercher ; Ctrl+K trouve n'importe quel titre ou ambiance ; un clic lance une ambiance ; on réduit en Ruban et on oublie.

FIRST VIEWPORT : barre de titre maison avec recherche centrale (Ctrl+K) ; rail de navigation de 76 px à gauche ; au centre « Maintenant » : rangée d'ambiances à lancer en un clic (tuiles génératives), puis « En rotation » et « À redécouvrir » tirés de l'historique ; à droite la colonne d'écoute de 360 px : pochette, titre, onde de progression, commandes, puis « À suivre ».

FORM : structure 1 sur 1, direction imposée par le propriétaire (canevas Ondify) ; seed: none (pinned) — « inspire-toi en, ce sera le thème par défaut de myvibes », traits gardés : palette sable, progression en onde, pochettes génératives.

Interaction signature : l'onde de progression. Sa forme est l'enveloppe réelle du fichier, calculée en tâche de fond par Rust ; tant qu'elle n'est pas mesurée, c'est une ligne droite (honnêteté). La partie jouée est sable.

FINISH : unreviewed and undocumented is unfinished; this build ends with the finish review, the verdict, DESIGN.md, and every shipping raster carrying its provenance
