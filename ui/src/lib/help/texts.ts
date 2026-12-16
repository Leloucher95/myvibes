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
    beginner: "Choisissez l'apparence qui vous plaît : des barres, une onde, un cercle, une aiguille… Tous montrent la même musique, seul le dessin change. Si l'ordinateur ralentit, préférez « Minimaliste » ou « Barres ». « Celui du thème » laisse chaque thème montrer le dessin qui lui va.",
    intermediate: "Barres, Spectre et Holographique montrent la répartition des graves aux aigus. Onde audio montre la forme du son. Vumètre montre le volume. Cercle et Particules réagissent surtout aux basses. Particules et Holographique dessinent davantage d'éléments : ils demandent un peu plus à la carte graphique.",
    advanced: "Tous les styles lisent la même mesure envoyée par le moteur audio environ 30 fois par seconde : 48 bandes logarithmiques de 30 Hz à 16 kHz (FFT de 2048 échantillons, fenêtre de Hann), 128 points de forme d'onde, niveaux RMS et crête sur une échelle de −60 à 0 dB. Rien n'est simulé : en pause, le dessin s'arrête. Rendu en canvas 2D.",
  },
  "viz.intensity": {
    title: "Intensité",
    short: "L'ampleur du dessin : plus haut, les formes montent davantage.",
    beginner: "Augmentez si le visualiseur bouge trop peu sur une musique calme. Diminuez s'il reste collé en haut sur une musique forte. Le son lui-même ne change pas.",
    intermediate: "L'intensité multiplie la hauteur des barres, l'amplitude de l'onde et la course de l'aiguille. Trop haute, les formes touchent le bord et les nuances disparaissent ; trop basse, les passages doux ne se voient plus. Aucun effet sur les performances.",
    advanced: "Facteur de 0,5 à 2 appliqué aux valeurs mesurées (comprises entre 0 et 1), puis écrêtage à 1. Le vumètre n'est pas concerné : son aiguille lit toujours le niveau mesuré. Purement visuel : ni le volume ni l'égaliseur ne sont modifiés.",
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
    advanced: "Rayon du flou en pixels : 0 à 32 px dans l'éditeur, jusqu'à 64 px dans un fichier de thème. Les grands panneaux n'utilisent pas backdrop-filter : une seule copie réduite de l'arrière-plan est floutée puis affichée derrière eux, et redessinée seulement quand le fond bouge. Les menus et les infobulles, petits, gardent backdrop-filter.",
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
    title: "Profil de rendu",
    short: "Le niveau d'effets visuels que Myvibes s'autorise sur cet ordinateur.",
    beginner: "« Économie » coupe presque tous les effets pour ménager l'ordinateur et la batterie. « Immersif » active tout. « Équilibré » est un compromis. En cas de doute, laissez « Automatique ».",
    intermediate: "Économie : vidéos et animations coupées, pas de flou, transitions instantanées, visualiseur simplifié. Équilibré : animations plafonnées, flou allégé, transitions raccourcies. Immersif : tous les effets, réduits d'eux-mêmes si l'affichage ralentit. La musique n'est jamais touchée : seul l'affichage change.",
    advanced: "« Automatique » choisit d'après le nombre de cœurs, la mémoire et la carte graphique détectés. En Équilibré et Immersif, si les images tardent, quatre réductions s'enchaînent : fréquence abaissée, vidéo remplacée par son image, flou coupé, animation de fond suspendue. Mesures réelles : Ctrl+Maj+M.",
  },
  "lyrics.offset": {
    title: "Décalage des paroles",
    short: "Avance ou retarde les paroles quand elles ne tombent pas en même temps que la voix.",
    beginner: "Si les paroles s'affichent trop tôt, appuyez sur « + » pour les retarder. Si elles arrivent trop tard, appuyez sur « − ». Le réglage est gardé pour ce titre.",
    intermediate: "Un décalage vient souvent d'une version différente du morceau : intro plus longue, version radio, vidéo avec une scène d'ouverture. Si l'écart change au fil du titre, ce ne sont pas les bonnes paroles : utilisez « Pas les bonnes paroles ? ».",
    advanced: "Valeur en secondes, de −10 à +10 par pas de 0,1 s, ajoutée à l'horodatage de chaque ligne ; positive = paroles plus tard. Enregistrée par couple artiste + titre, sans modifier le fichier audio ni le fichier .lrc. Sans effet sur des paroles non synchronisées.",
  },
  "lyrics.search": {
    title: "Recherche des paroles",
    short: "Où Myvibes cherche les paroles, et pourquoi il n'en affiche parfois aucune.",
    beginner: "Myvibes regarde d'abord à côté du fichier (un fichier .lrc) et dans le fichier lui-même. Si vous l'autorisez, il cherche ensuite sur LRCLIB, une base de paroles libre. Il n'affiche des paroles trouvées en ligne que s'il est sûr que ce sont celles de votre morceau ; sinon il vous les propose à vérifier, ou n'affiche rien plutôt que les paroles d'une autre chanson.",
    intermediate: "Un titre de vidéo (« Official Video », « feat. ») est nettoyé avant la recherche. Si l'artiste ou le titre du fichier sont faux, « Corriger le titre ou l'artiste » change seulement ce qui est cherché : votre bibliothèque et vos fichiers ne bougent pas. Une version live, remix, acoustique ou accélérée n'est jamais prise pour la version studio. « Importer un fichier LRC » garde une copie des paroles dans les données de Myvibes, jamais à côté du morceau.",
    advanced: "Ordre : fichier importé, paroles choisies par vous, « même nom.lrc », « Artiste - Titre.lrc », tags, puis LRCLIB (fiche exacte, artiste + titre, titre seul, mots-clés). Affichées d'office : titre et artiste proches, même version, durée à 5 s près. Proposées à vérifier : titre et artiste à moitié proches, durée à 20 s près. Une absence de résultat est gardée 7 jours, une réponse trouvée jusqu'à « Relancer la recherche ». Une demande d'attente de LRCLIB est toujours respectée.",
  },
  "audio.normalize": {
    title: "Normalisation du volume",
    short: "Fait sonner tous les morceaux aussi fort, sans toucher au bouton de volume.",
    beginner: "Certains morceaux sont enregistrés plus fort que d'autres. Activé, Myvibes écoute une fois chaque morceau en arrière-plan pour mesurer son niveau, puis le baisse ou le monte un peu à la lecture. Un morceau pas encore mesuré est lu tel quel. Vos fichiers ne sont jamais modifiés.",
    intermediate: "La mesure suit la norme EBU R128 : c'est la sonie perçue sur tout le morceau, pas seulement son pic. Chaque morceau est ramené au même niveau de référence. Un morceau calme n'est monté que jusqu'où son échantillon le plus fort atteindrait le maximum ; l'égaliseur, appliqué ensuite, peut encore ajouter du niveau. La plupart des morceaux récents sont donc baissés.",
    advanced: "Sonie intégrée (ITU-R BS.1770, portes à −70 LUFS et −10 LU) et crête d'échantillon, mesurées sur le flux décodé par symphonia dans un fil d'exécution en priorité d'arrière-plan. Valeurs stockées dans myvibes.db avec la date du fichier : un fichier modifié est mesuré à nouveau. Gain par morceau = −18 LUFS (référence ReplayGain 2.0) moins la sonie mesurée, plafonné à 1/crête, appliqué avant l'égaliseur. Pas de gain par album.",
  },
  "library.enrich": {
    title: "Compléter les informations manquantes",
    short: "Cherche en ligne l'album, l'année et la pochette que vos fichiers n'indiquent pas.",
    beginner: "Certains fichiers n'ont ni nom d'album, ni année, ni image. Activé, Myvibes les cherche sur MusicBrainz, une base de données musicale publique. Pour cela, l'artiste et le titre de ces morceaux sont envoyés à ce service. Rien n'est changé dans vos fichiers, et vous pouvez tout retirer d'un clic.",
    intermediate: "Seuls les morceaux incomplets sont recherchés, et seuls leurs champs vides sont remplis : une information déjà présente, ou corrigée par vous, n'est jamais remplacée. Un résultat n'est retenu que si le titre, l'artiste et la durée concordent avec le fichier, ainsi que l'album quand le fichier en indique un ; sinon rien n'est rempli. La recherche avance d'un morceau par seconde environ, comme le demande le service.",
    advanced: "Requête de recherche d'enregistrements MusicBrainz (titre et artiste principal), puis choix d'une sortie officielle publiée sous le même artiste : album avant EP et single, sans compilation, durée à 3 secondes près, la plus ancienne. Pochette lue sur la Cover Art Archive (groupe de sorties, 500 pixels), redirections limitées aux hôtes archive.org. Champs remplis notés dans myvibes.db pour pouvoir les retirer. Client identifié par le nom et la version de l'application.",
  },
  "eq.preamp": {
    title: "Préamplification",
    short: "Le niveau général du son avant l'égaliseur.",
    beginner: "Si vous montez des bandes, baissez le préampli d'autant : cela évite que le son sature et grésille. À 0 dB, il ne change rien. Pour écouter plus fort, utilisez plutôt le volume.",
    intermediate: "Renforcer une bande ajoute du niveau. Quand le total dépasse le maximum, les crêtes sont coupées et le son devient dur. Les préréglages fournis baissent le préampli de la valeur de leur plus forte hausse. Un message vous prévient quand il y a un risque.",
    advanced: "Gain de −24 à +12 dB appliqué avant les filtres. La marge conseillée vaut l'opposé de la plus forte hausse (bandes, basses ou aigus). En sortie, un plafond dur écrête à pleine échelle : il empêche tout dépassement, pas la distorsion d'écrêtage.",
  },
  "eq.bass": {
    title: "Basses",
    short: "Renforce ou atténue l'ensemble des graves.",
    beginner: "Vers la droite, les basses et la grosse caisse prennent de l'ampleur. Vers la gauche, le son devient plus léger. Sur de petites enceintes, une forte hausse fait surtout saturer.",
    intermediate: "Ce réglage agit d'un bloc sur tous les graves, alors que les bandes de gauche de l'égaliseur les corrigent une à une. Les deux s'additionnent. De petites enceintes ne peuvent pas reproduire les graves très profonds : les pousser ne fait que consommer de la marge.",
    advanced: "Filtre en plateau bas (low shelf) à 100 Hz, pente douce, de −15 à +15 dB, placé avant les bandes. En dessous de 0,05 dB d'écart, il est retiré de la chaîne.",
  },
  "eq.treble": {
    title: "Aigus",
    short: "Renforce ou atténue l'ensemble des aigus.",
    beginner: "Vers la droite, le son gagne en clarté et en brillance. Trop haut, les « s » sifflent et l'écoute fatigue. Vers la gauche, le son devient plus doux, plus feutré.",
    intermediate: "Utile pour redonner de la clarté à un casque sourd, ou pour adoucir un enregistrement agressif. Ce réglage agit d'un bloc sur tous les aigus et s'ajoute aux bandes de droite. Une hausse fait aussi ressortir le souffle des vieux enregistrements.",
    advanced: "Filtre en plateau haut (high shelf) à 8 kHz, pente douce, de −15 à +15 dB, placé avant les bandes. En dessous de 0,05 dB d'écart, il est retiré de la chaîne.",
  },
  "eq.bands": {
    title: "Bandes de l'égaliseur",
    short: "Chaque curseur renforce ou atténue une zone du son, des graves (à gauche) aux aigus (à droite).",
    beginner: "Montez un curseur pour entendre davantage cette zone, baissez-le pour l'atténuer. Survolez une bande : sa description s'affiche sous l'égaliseur. Procédez par petites touches et comparez avec le bouton « Comparer ».",
    intermediate: "Baisser ce qui gêne donne souvent un meilleur résultat que monter ce qui manque, et ne risque pas de saturer. Dix bandes permettent un réglage fin ; cinq bandes, plus larges, un réglage rapide. Changer le nombre de bandes remet les curseurs à zéro.",
    advanced: "Filtres en cloche (peaking) de −15 à +15 dB. Dix bandes : 31 Hz à 16 kHz par octave, Q = 1,1. Cinq bandes : 60, 250 Hz, 1, 4 et 12 kHz, Q = 0,7. Une bande à moins de 0,05 dB de zéro est retirée de la chaîne. Désactivé, l'égaliseur laisse passer le signal à l'identique.",
  },
  "eq.compare": {
    title: "Comparer sans égaliseur",
    short: "Fait entendre le son d'origine, sans toucher à vos réglages.",
    beginner: "Appuyez pour entendre la musique sans l'égaliseur, appuyez de nouveau pour revenir à vos réglages. C'est le moyen le plus sûr de savoir si une correction améliore vraiment le son.",
    intermediate: "Un son plus fort paraît presque toujours meilleur : si votre réglage augmente le niveau, baissez le préampli pour comparer à volume proche. La comparaison s'arrête d'elle-même quand vous quittez cet écran ou passez en mode immersif.",
    advanced: "Contournement exact : pendant la comparaison, les échantillons traversent l'égaliseur sans aucune modification, préampli compris. L'état n'est pas enregistré et les réglages ne sont pas modifiés.",
  },
  "eq.presets": {
    title: "Préréglages",
    short: "Des courbes prêtes à l'emploi, et les vôtres.",
    beginner: "Choisissez un préréglage pour l'appliquer d'un coup, puis ajustez à votre goût. Aucune courbe n'est la meilleure pour tout le monde : fiez-vous à vos oreilles. « Remettre à plat » annule tout.",
    intermediate: "Les préréglages fournis sont des points de départ par style de musique. Pour garder vos propres réglages, donnez-leur un nom et enregistrez-les : ils apparaissent ensuite dans la liste, précédés d'une étoile, et se suppriment d'un clic.",
    advanced: "Les préréglages fournis sont définis sur dix bandes et recalculés par interpolation sur cinq ; ils remettent basses et aigus à zéro et règlent le préampli à l'opposé de leur plus forte hausse. Un préréglage personnel mémorise tout : bandes, basses, aigus, préampli et nombre de bandes.",
  },
  "typo.spacing": {
    title: "Espacement des lettres",
    short: "L'écart entre les caractères du texte.",
    beginner: "Un peu plus d'espace peut rendre un petit texte plus facile à lire. Trop d'espace disloque les mots et fait couper les titres plus tôt. À zéro, la police garde son dessin d'origine.",
    intermediate: "Les polices sont dessinées pour être lues à l'espacement prévu : restez près de zéro pour le texte courant. Une légère hausse aide les textes en petites tailles ou en capitales ; une valeur négative resserre les grands titres.",
    advanced: "Valeur en em calculée sur la taille de base du texte, de −0,02 à +0,10, appliquée au texte de l'interface, champs et boutons compris ; les quelques intitulés qui ont leur propre espacement (en-têtes de colonnes) ne changent pas. Les titres de morceaux tronqués par des points de suspension le sont d'autant plus tôt que l'espacement est grand.",
  },
  "typo.line": {
    title: "Hauteur de ligne",
    short: "L'espace vertical entre deux lignes de texte.",
    beginner: "Plus haut, le texte respire et se lit plus facilement sur plusieurs lignes. Plus bas, on affiche davantage de contenu, mais les lignes se serrent.",
    intermediate: "Ce réglage change surtout les paragraphes : descriptions, aides, messages. Les listes de titres gardent leur hauteur de rangée. Les paroles ont leur propre interligne, réglé pour la lecture à distance.",
    advanced: "Multiple sans unité de la taille du texte, de 1,20 à 1,80 (1,40 par défaut), appliqué à l'élément racine du contenu et hérité. Les composants à hauteur fixe (rangées de la bibliothèque, barre de lecture) ne changent pas de taille.",
  },
  "downloads.parallel": {
    title: "Téléchargements simultanés",
    short: "Le nombre de morceaux téléchargés en même temps ; les autres attendent leur tour.",
    beginner: "Avec 1, les morceaux arrivent l'un après l'autre. Avec plus, une longue liste se termine plus vite si votre connexion suit. Si Internet devient lent pour le reste de la maison, baissez ce nombre.",
    intermediate: "Chaque téléchargement en cours partage la connexion, et chaque fichier est ensuite converti et vérifié, ce qui occupe le processeur et le disque. Sur une connexion ou un ordinateur modestes, commencez par 1 ou 2 et n'augmentez que si la file avance réellement plus vite. Un nombre élevé peut aussi amener une source à ralentir ou refuser des demandes.",
    advanced: "De 1 à 4 tâches actives à la fois (analyse, téléchargement ou vérification) ; les suivantes restent « En attente » et partent par ordre de priorité. Chaque tâche lance ses propres yt-dlp (plusieurs pendant l'analyse des versions), puis FFmpeg et FFprobe. La vitesse et le temps restant affichés sont ceux rapportés par yt-dlp ; rien n'est affiché quand il ne les donne pas.",
  },
  "studio.quality": {
    title: "Qualité de la vidéo",
    short: "La taille de l'image et sa fluidité : plus haut, plus net, mais plus lourd pour l'ordinateur.",
    beginner: "Commencez par « Équilibré » : c'est la qualité habituelle d'une vidéo YouTube en HD. Si la vidéo saccade ou si l'ordinateur chauffe, prenez « Performance ». « Qualité » rend les animations plus fluides mais demande davantage à l'ordinateur pendant tout le morceau.",
    intermediate: "L'enregistrement filme le mode plein écran pendant que le morceau joue : l'ordinateur dessine et compresse l'image en même temps. Performance donne du 1280×720 à 30 images par seconde, Équilibré du 1920×1080 à 30, Qualité du 1920×1080 à 60. « Format natif » garde la taille de votre écran. Le son vient toujours du fichier du morceau, sans votre égaliseur ni votre volume.",
    advanced: "Capture de la seule fenêtre de Myvibes par Windows Graphics Capture (filtre gfxcapture de FFmpeg), mise à l'échelle par la carte graphique, conversion en 4:2:0 BT.709, encodage H.264 par le premier encodeur qui fonctionne (NVENC, Quick Sync, AMF, Media Foundation, puis x264) à 5, 8 ou 12 Mb/s, une image clé toutes les deux secondes. Son AAC 192 kb/s à 48 kHz, décalé du temps mesuré entre la première image et le début de la lecture.",
  },
} satisfies Record<string, HelpText>;

export type HelpId = keyof typeof HELP;
