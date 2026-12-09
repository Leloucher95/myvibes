# Feuille de route « Sable » (nouveau thème par défaut)

Source : canevas « Myvibes · écrans », page **Sable · refonte** (sources dans `docs/product/screens/project/Sable-*.dc.html`),
`PRODUCT.md`, direction `.impeccable/surfaces/ui-src-app-svelte.md`. Écrans validés par le propriétaire le 9 décembre 2026.

Sable s'ajoute aux 13 univers (il ne les remplace pas) et devient le thème par défaut. Moment servi en priorité :
**l'écoute de fond**. Traits non négociables : palette sable, progression en onde, pochettes génératives.

Un plan par phase, écrit au moment où la phase démarre (le code de la phase précédente change les noms disponibles).
Chaque phase se termine par : tests verts, revue, fusion dans `main`.

| Phase | Contenu | Plan | Dépend de |
|---|---|---|---|
| S1 ✅ | Univers et thème `sable` (palette, Manrope, matière mate), thème par défaut d'une installation neuve, **pochettes génératives** (réglage, partout où une pochette manque) — fait sur la branche de la phase, pas encore fusionné | `2026-12-09-sable-phase1-theme-et-pochettes.md` | — |
| S2 | **Onde réelle** : enveloppe de chaque fichier mesurée par Rust en tâche de fond (migration 7, comme `loudness.rs`), `WaveSeek` (ligne droite tant que rien n'est mesuré, partie jouée en sable) | à écrire | S1 |
| S3 | **Colonne d'écoute** : valeur `player: column`, `ListeningColumn` à droite (pochette, onde, commandes, file « À suivre » extraite de `QueuePanel`), choix « Disposition » à trois options (colonne, barre en bas, panneaux flottants) | à écrire | S2 |
| S4 | **Ruban** (fenêtre étroite ancrée au bord de l'écran, commande Rust sous verrou, `minWidth` abaissé) et **Pastille** (variante `mini`, onde en bas, commandes au survol) | à écrire | S3 |
| S5 | Écrans : accueil « Maintenant » (mix du jour, en rotation, à redécouvrir, ajoutés), Bibliothèque › Genres en deux volets (liste, page de genre A→Z, mix du genre), recherche Ctrl K étendue aux morceaux et albums, Téléchargements, Réglages › Apparence (carte Sable) | à écrire | S3 |

## Décisions déjà prises (toutes phases)

- Sable est un **univers** (`universe: sable`) et un **thème livré** (`themes/sable/theme.json`) : données validées en Rust,
  aucune CSS ni script dans le thème (règle 3). Ce qui est nouveau (colonne, onde, pastille) s'écrit dans l'app.
- Thème par défaut : appliqué quand aucun thème n'a été choisi (`theme.active` absent). Un thème déjà choisi n'est jamais
  remplacé.
- Le sable `#D4B48C` est réservé à ce qui joue (onde, morceau en cours) ; tout le reste en anthracite et blanc cassé.
- L'onde ne montre que l'enveloppe mesurée par Rust ; sans mesure, une ligne droite (règle 5, honnêteté).
- Pochettes génératives : uniquement affichées, jamais écrites dans un fichier ni dans la base ; décoratives pour les
  lecteurs d'écran.
- Aucun chiffre de performance annoncé sans relevé Ctrl+Maj+M sur le HP 250 G7.
- Mix du jour et regroupement des genres : faits (branche `feat/genres`, règles de Mornye).
