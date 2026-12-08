# Scènes vidéo : sources et licences

Myvibes ne livre aucune vidéo dans son installateur. Le catalogue ci-dessous est une liste d'adresses
(`src-tauri/src/scene_catalog.json`) : une scène n'est téléchargée que lorsque l'utilisateur la demande,
depuis Wikimedia Commons, et sa source reste affichée à côté d'elle dans Réglages › Arrière-plan.

Seules les vignettes (`ui/public/scenes/*.jpg`, images extraites de ces vidéos par Wikimedia) sont
livrées avec l'application, sous la même licence que la vidéo correspondante.

Chaque entrée a été contrôlée le 2026-11-30 : licence et auteur lus dans les métadonnées de
Wikimedia Commons, fichier joignable, taille inférieure à 32 Mo. Les licences CC BY demandent de citer
l'auteur : c'est fait ici et dans l'application.

| Scène | Auteur | Licence | Source | Fichier |
|---|---|---|---|---|
| Lac en forêt | BLM Oregon & Washington | [Domaine public](https://creativecommons.org/publicdomain/mark/1.0/) | [page](https://commons.wikimedia.org/wiki/File:Lost_Lake_(33470477832).webm) | 1080p, 12 s, 15.6 Mo |
| Vagues à la surface | Mostafameraji | [CC0](https://creativecommons.org/publicdomain/zero/1.0/deed.en) | [page](https://commons.wikimedia.org/wiki/File:Ocean_surface_waves_09.ogv) | 480p, 11 s, 0.9 Mo |
| Poissons sur un récif | underwatercam | [CC BY 3.0](https://creativecommons.org/licenses/by/3.0) | [page](https://commons.wikimedia.org/wiki/File:Tropical_Fish_Banner_Fish_on_Coral_Reef.webm) | 1080p, 13 s, 10.4 Mo |
| Pluie sur la vitre, ville de nuit | slavikfi (Vjatseslav Robtsenkov) | [CC0](https://creativecommons.org/publicdomain/zero/1.0/deed.en) | [page](https://commons.wikimedia.org/wiki/File:Raindrops_against_the_window_in_the_night_city,_Las_Palmas.webm) | 720p, 18 s, 6.5 Mo |
| Nuages sur le canyon | Extemporalist | [CC0](https://creativecommons.org/publicdomain/zero/1.0/deed.en) | [page](https://commons.wikimedia.org/wiki/File:Timelapse_of_Clouds_over_Bellevue_Canyon.webm) | 1080p, 30 s, 14.5 Mo |
| Aurore boréale | Harriniva Hotels&Safaris | [CC BY 3.0](https://creativecommons.org/licenses/by/3.0) | [page](https://commons.wikimedia.org/wiki/File:Aurora_borealis_timelapse.webm) | 1080p, 128 s, 24.8 Mo |
| Nuages d'hiver sur la montagne | Extemporalist | [CC0](https://creativecommons.org/publicdomain/zero/1.0/deed.en) | [page](https://commons.wikimedia.org/wiki/File:Winter_Timelapse_of_Clouds_Roiling_over_Rimrock_on_Okanagan_Mountain.webm) | 480p, 60 s, 5.0 Mo |
| Montagnes suisses | jendall | [CC BY 3.0](https://creativecommons.org/licenses/by/3.0) | [page](https://commons.wikimedia.org/wiki/File:Timelapse_of_Swiss_mountains.webm) | 1080p, 67 s, 19.8 Mo |
| Rapides et chutes | Cbaile19 | [CC0](https://creativecommons.org/publicdomain/zero/1.0/deed.en) | [page](https://commons.wikimedia.org/wiki/File:Rapids_and_Falls_of_the_Youghiogheny_at_Ohiopyle.webm) | 480p, 176 s, 23.3 Mo |
| Feu | Mostafameraji | [CC0](https://creativecommons.org/publicdomain/zero/1.0/deed.en) | [page](https://commons.wikimedia.org/wiki/File:Fire_%D8%A2%D8%AA%D8%B4_08.ogv) | 1080p, 21 s, 7.6 Mo |
| Neige sous un lampadaire | W.carter | [CC BY 4.0](https://creativecommons.org/licenses/by/4.0) | [page](https://commons.wikimedia.org/wiki/File:Snow_under_LED_street_light_in_Tuntorp,_Brastad.webm) | 1080p, 35 s, 7.2 Mo |

## Autres sources

- **Pixabay** (facultatif, clé personnelle de l'utilisateur) : vidéos sous la
  [licence de contenu Pixabay](https://pixabay.com/service/license-summary/). L'application affiche
  « Vidéos fournies par Pixabay », l'auteur et le lien de chaque résultat, et garde les réponses 24 heures,
  comme le demandent les [conditions de l'API](https://pixabay.com/api/docs/).
- **Pexels** : non intégré. Les règles de son API interdisent de proposer ses contenus comme fonds d'écran.
- **Mixkit** : non intégré (pas d'API, redistribution interdite).
- **Vidéos personnelles** : copiées telles quelles dans le dossier de Myvibes ; leurs droits restent ceux de
  l'utilisateur.
- **Image du thème Nature** (`themes/nature/foret.webp`) : fournie par le propriétaire du projet, tirée de
  Wallhaven (référence `v9o2e8`) ; auteur et licence non identifiés. Incluse sur décision du propriétaire
  (8 décembre 2026) ; à remplacer par une image sous licence connue si ses droits ne peuvent être établis.
