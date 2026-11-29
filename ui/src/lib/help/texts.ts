/** Contextual help: what each setting is for, at three levels of detail. Data only; shown by `ui/Help.svelte`. */
export type HelpLevel = "beginner" | "intermediate" | "advanced";

export const LEVELS: { id: HelpLevel; label: string }[] = [
  { id: "beginner", label: "Débutant" },
  { id: "intermediate", label: "Intermédiaire" },
  { id: "advanced", label: "Avancé" },
];

export interface HelpText {
  title: string;
  /** One sentence, shown first whatever the level. */
  short: string;
  beginner: string;
  intermediate: string;
  advanced: string;
}

// No performance figure here: only what the code does. Measures belong to the screen opened by Ctrl+Maj+M.
export const HELP = {
  "viz.style": {
    title: "Style du visualiseur",
    short: "La forme du dessin qui bouge avec la musique.",
    beginner: "Choisissez l'apparence qui vous plaît : des barres, une onde, un cercle, une aiguille… Tous montrent la même musique, seul le dessin change. Si l'ordinateur ralentit, préférez « Minimaliste » ou « Barres ».",
    intermediate: "Barres, Spectre et Holographique montrent la répartition des graves aux aigus. Onde audio montre la forme du son. Vumètre montre le volume. Cercle et Particules réagissent surtout aux basses. Particules et Holographique dessinent davantage d'éléments : ils demandent un peu plus à la carte graphique.",
    advanced: "Tous les styles lisent la même mesure envoyée par le moteur audio environ 30 fois par seconde : 48 bandes logarithmiques de 30 Hz à 16 kHz (FFT de 2048 échantillons, fenêtre de Hann), 128 points de forme d'onde, niveaux RMS et crête sur une échelle de −60 à 0 dB. Rien n'est simulé : en pause, le dessin s'arrête. Rendu en canvas 2D.",
  },
  "viz.intensity": {
    title: "Intensité",
    short: "L'ampleur du dessin : plus haut, les formes montent davantage.",
    beginner: "Augmentez si le visualiseur bouge trop peu sur une musique calme. Diminuez s'il reste collé en haut sur une musique forte. Le son lui-même ne change pas.",
    intermediate: "L'intensité multiplie la hauteur des barres, l'amplitude de l'onde et la course de l'aiguille. Trop haute, les formes touchent le bord et les nuances disparaissent ; trop basse, les passages doux ne se voient plus. Aucun effet sur les performances.",
    advanced: "Facteur de 0,5 à 2 appliqué aux valeurs mesurées (comprises entre 0 et 1), puis écrêtage à 1. Avec le vumètre, le niveau affiché n'est donc plus une lecture exacte en dB dès que l'intensité diffère de 1. Purement visuel : ni le volume ni l'égaliseur ne sont modifiés.",
  },
  "viz.speed": {
    title: "Vitesse",
    short: "La rapidité de ce qui bouge tout seul : retombée des pics, particules, rotation.",
    beginner: "Plus lent donne un rendu calme, plus rapide un rendu nerveux. Cela ne change ni la musique ni la précision du dessin.",
    intermediate: "La vitesse règle la retombée des petits repères au-dessus des barres, la montée des particules, la rotation du cercle et le retour du repère de crête du vumètre. Les formes elles-mêmes suivent toujours la musique en direct.",
    advanced: "Facteur de 0,25 à 2 appliqué aux déplacements calculés à chaque image dessinée. Il ne change pas le nombre d'images par seconde : celui-ci dépend du moteur audio (environ 30 mesures par seconde) et du profil de performance.",
  },
  "viz.size": {
    title: "Taille",
    short: "La place que le dessin occupe dans son cadre.",
    beginner: "À 100 %, le visualiseur remplit tout son cadre. Réduisez pour laisser de l'air autour, par exemple en mode immersif.",
    intermediate: "Le dessin est réduit et centré dans son cadre. Utile quand le visualiseur est dans une grande zone et que vous préférez un rendu discret. Le cadre lui-même ne change pas de taille : sur l'accueil, redimensionnez le module avec « Modifier la disposition ».",
    advanced: "Part de la zone utilisée, de 40 % à 100 %, appliquée en largeur et en hauteur avec centrage. La surface redessinée à chaque image reste celle du cadre entier.",
  },
  "viz.reactivity": {
    title: "Réactivité",
    short: "À quel point le dessin suit les changements rapides de la musique.",
    beginner: "Vers la droite, le visualiseur réagit au quart de tour, au risque de trembler. Vers la gauche, il glisse en douceur mais suit moins bien les coups de batterie.",
    intermediate: "La réactivité lisse le mouvement entre deux mesures. Une valeur haute convient aux musiques rythmées ; une valeur basse aux ambiances calmes ou si le scintillement vous gêne. L'onde audio n'est jamais lissée : elle montre toujours le son tel quel.",
    advanced: "Lissage exponentiel par image : nouvelle valeur = ancienne + (mesure − ancienne) × k, avec k = 0,15 + 0,85 × réactivité. Il s'ajoute au lissage du moteur (montée immédiate, descente progressive). À 1, chaque mesure est affichée telle qu'elle arrive.",
  },
  "viz.detail": {
    title: "Niveau de détail",
    short: "Le nombre d'éléments dessinés : plus fin est plus précis, mais demande plus à l'ordinateur.",
    beginner: "« Léger » dessine peu d'éléments et convient aux ordinateurs modestes. « Fin » en dessine beaucoup pour un rendu plus riche. En cas de saccades, choisissez « Léger ».",
    intermediate: "Le détail règle le nombre de barres, la finesse de l'onde et le nombre maximal de particules. Le profil de performance « Équilibré » plafonne le détail à « Normal » ; seul le profil « Immersif » autorise « Fin ».",
    advanced: "Léger : 16 bandes, 48 points d'onde, 40 particules au plus. Normal : 32 bandes, 96 points, 90 particules. Fin : 48 bandes (tout ce que le moteur mesure), 128 points, 160 particules. Les bandes sont regroupées en gardant la plus forte de chaque groupe.",
  },
  "viz.colors": {
    title: "Couleurs",
    short: "D'où viennent les couleurs du visualiseur.",
    beginner: "« Couleur du thème » s'accorde toujours avec le reste de l'application. « Deux couleurs » fait un dégradé entre les deux teintes de votre choix. « Arc-en-ciel » colore les graves en violet et les aigus en rouge.",
    intermediate: "Avec « Couleur du thème », changer de thème change aussi le visualiseur. Les deux autres modes gardent vos couleurs quel que soit le thème : vérifiez qu'elles restent lisibles sur un fond clair comme sur un fond sombre.",
    advanced: "Thème : jeton d'accent du thème actif, relu environ une fois par seconde. Deux couleurs : interpolation linéaire en RVB entre les deux teintes, selon la position de l'élément. Arc-en-ciel : teinte de 260° à 0° selon la fréquence, saturation et luminosité fixes.",
  },
  "look.blur": {
    title: "Flou des panneaux",
    short: "À quel point l'arrière-plan est flouté derrière les panneaux.",
    beginner: "Un flou plus fort renforce l'effet de verre et rend le texte plus facile à lire sur une image chargée. Il demande davantage à la carte graphique : en cas de saccades, réduisez-le.",
    intermediate: "Le flou n'a d'effet que si les panneaux sont en partie transparents (voir « Opacité des panneaux »). Il est coupé automatiquement en profil Économie, et vous pouvez le couper vous-même dans les réglages de performance.",
    advanced: "Rayon en pixels du filtre d'arrière-plan (backdrop-filter) : 0 à 32 px dans l'éditeur, jusqu'à 64 px dans un fichier de thème. Le coût croît avec la surface floutée et le rayon ; il est payé à chaque image dès que le fond est animé.",
  },
  "look.opacity": {
    title: "Opacité des panneaux",
    short: "À quel point on voit l'arrière-plan à travers les panneaux.",
    beginner: "À 100 %, les panneaux sont pleins et le texte est le plus lisible. Plus bas, l'arrière-plan transparaît : c'est plus beau avec une belle image, mais le texte peut devenir moins net.",
    intermediate: "Une opacité basse va de pair avec un flou marqué, qui garde le texte lisible. Les menus, fenêtres et notifications restent toujours plus opaques que les panneaux, car ils portent du texte par-dessus du contenu.",
    advanced: "Part de la couleur de surface mélangée à la transparence, de 0,2 à 1. Les couches flottantes utilisent (opacité + 2) ÷ 3. Sans flou, une valeur basse sur un fond contrasté peut faire passer le texte sous le seuil de contraste AA.",
  },
  "look.glass": {
    title: "Reflets de verre",
    short: "Des bords lumineux et des couleurs plus vives derrière les panneaux, comme une vitre épaisse.",
    beginner: "À zéro, les panneaux sont plats. En montant, leur bord supérieur s'éclaire et l'intérieur prend du volume, comme du verre. C'est un effet décoratif.",
    intermediate: "L'effet se voit surtout avec des panneaux translucides et un arrière-plan coloré. Il s'applique aussi aux boutons, menus et fenêtres. Il coûte peu, sauf la saturation ajoutée au flou d'arrière-plan.",
    advanced: "Valeur de 0 à 1 qui pondère quatre ombres internes (liseré clair en haut, liseré faible en bas, lueur haute, ombre basse) et la saturation du filtre d'arrière-plan, jusqu'à +60 %. Sans flou actif, seules les ombres internes restent.",
  },
  "look.motion": {
    title: "Vitesse des animations",
    short: "La durée des transitions de l'interface et le rythme des fonds animés.",
    beginner: "À zéro, tout change instantanément, sans animation. Plus haut, les transitions sont plus lentes et plus visibles. Choisissez ce qui vous paraît confortable.",
    intermediate: "Ce réglage agit sur les survols, les ouvertures de panneaux et l'arrière-plan animé. Si Windows est réglé pour réduire les animations, Myvibes les coupe quel que soit ce réglage.",
    advanced: "Multiplicateur de 0 à 2 dans l'éditeur (jusqu'à 3 dans un fichier de thème) appliqué aux deux durées de base, 120 ms et 220 ms. Forcé à 0 par le profil Économie et par la préférence système « réduire les animations ».",
  },
  "perf.profile": {
    title: "Profil de performance",
    short: "Le niveau d'effets visuels que Myvibes s'autorise sur cet ordinateur.",
    beginner: "« Économie » coupe presque tous les effets pour ménager l'ordinateur et la batterie. « Immersif » active tout. « Équilibré » est un compromis. En cas de doute, laissez « Automatique ».",
    intermediate: "Économie : fond fixe, pas de flou, visualiseur simplifié. Équilibré : animations plafonnées, flou léger. Immersif : tous les effets, réduits d'eux-mêmes si l'affichage ralentit. La musique n'est jamais touchée : seul l'affichage change.",
    advanced: "« Automatique » choisit d'après le nombre de cœurs, la mémoire et la carte graphique détectés. En Équilibré et Immersif, si les images tardent, quatre réductions s'enchaînent : fréquence abaissée, vidéo remplacée par son image, flou coupé, animation de fond suspendue. Mesures réelles : Ctrl+Maj+M.",
  },
  "lyrics.offset": {
    title: "Décalage des paroles",
    short: "Avance ou retarde les paroles quand elles ne tombent pas en même temps que la voix.",
    beginner: "Si les paroles s'affichent trop tôt, appuyez sur « + » pour les retarder. Si elles arrivent trop tard, appuyez sur « − ». Le réglage est gardé pour ce titre.",
    intermediate: "Un décalage vient souvent d'une version différente du morceau : intro plus longue, version radio, vidéo avec une scène d'ouverture. Si l'écart change au fil du titre, ce ne sont pas les bonnes paroles : utilisez « Pas les bonnes paroles ? ».",
    advanced: "Valeur en secondes, de −10 à +10 par pas de 0,1 s, ajoutée à l'horodatage de chaque ligne ; positive = paroles plus tard. Enregistrée par couple artiste + titre, sans modifier le fichier audio ni le fichier .lrc. Sans effet sur des paroles non synchronisées.",
  },
} satisfies Record<string, HelpText>;

export type HelpId = keyof typeof HELP;
