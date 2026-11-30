# Feuille de route « univers visuels » (Prompt_global_My_Vibes)

Source : `C:\Users\zBOOK\Downloads\Prompt_global_My_Vibes.txt` (sections 2 à 18 ; la
section 1 est absente du fichier). Le document couvre plusieurs sous-systèmes
indépendants : un plan d'implémentation par phase, écrit au moment où la phase démarre
(le code de la phase précédente change les noms et interfaces disponibles).

Chaque phase se termine par : tests verts, revue, fusion dans `main`, installateur signé.

| Phase | Contenu (sections du prompt) | Plan | Dépend de |
|---|---|---|---|
| 1 | Fond indépendant du thème, scènes personnelles, préréglages thème+fond, interrupteurs vidéo/animations/flou, écran de mesures (§3, §12 en partie, base du §17) | `2026-11-29-phase1-fond-independant-et-mesures.md` | — |
| 2 | Mode plein écran 3 zones (référence Cyberpunk) : zones masquables/redimensionnables, restauration ; paroles v2 : nettoyage des titres, score de confiance, choix manuel, correction mémorisée, décalage, taille/police (§5, §11) | `2026-11-29-phase2-mode-immersif-et-paroles.md` | 1 |
| 3 | Visualiseurs : barres, onde, cercle, spectre, vumètre, particules, holographique, minimaliste ; données réelles (spectre 48 bandes + forme d'onde + RMS exposés par le moteur) ; réglages ; aide contextuelle à 3 niveaux (§8, §13, §15) | `2026-11-29-phase3-visualiseurs-et-aide.md` | 1 |
| 4 | Égaliseur expliqué (bandes réelles uniquement), avant/après, profils ; typographie (polices installées, titres, paroles, aperçu) ; lisibilité des téléchargements (compteurs, tailles) (§9, §10, §14) | `2026-11-30-phase4-egaliseur-typographie-telechargements.md` | 3 (composant d'aide) |
| 5 | Bibliothèque de scènes vidéo : catalogue vérifié livré + Pexels/Pixabay avec clé fournie par l'utilisateur, aperçu, téléchargement à la demande, cache, licences, suppression (§4, §18 licences) | `2026-11-30-phase5-bibliotheque-de-scenes.md` | 1 |
| 6 | Les 11 univers : schéma de thème étendu (disposition, style de lecteur, visualiseur, mini-lecteur, matériaux, animations choisis dans une liste blanche — pas de code dans les thèmes), un thème à la fois (§2, §6, §7) | à écrire | 2, 3, 5 |

## Décisions déjà prises (s'appliquent à toutes les phases)

- Les thèmes restent des **données** validées en Rust (CLAUDE.md règle 3) : un « univers »
  choisit parmi des composants fournis par Myvibes, il n'apporte ni CSS libre ni script.
- Aucune recherche « par fragment de paroles » : LRCLIB ne la propose pas (prompt §11, ne
  pas prétendre).
- Aucune analyse audio simulée : les visualiseurs ne lisent que ce que le moteur Rust
  mesure (CLAUDE.md règle 1, prompt §8).
- Pixabay exige une clé : facultative, saisie par l'utilisateur ; sans clé, catalogue vérifié
  uniquement (règle « jamais de compte »). Pexels a été écarté en phase 5 : les règles de son API
  interdisent de proposer ses contenus comme fonds d'écran.
- Les mesures CPU/RAM/fluidité sur le HP 250 G7 sont faites par le propriétaire avec
  l'écran de mesures de la phase 1 ; aucun chiffre non mesuré n'est publié.
- Illustrations « Animé » : licence libre ou créations originales uniquement.
