// The settings screens, and what the settings search knows about each of them.

export const TABS = [
  { id: "appearance", label: "Apparence", summary: "thème, univers, performances", keywords: ["theme", "couleur", "univers", "eco", "profil", "performance", "contraste"] },
  { id: "background", label: "Fond", summary: "arrière-plan, effets, combinaisons", keywords: ["fond", "arriere-plan", "wallpaper", "image", "video", "preset", "combinaison", "flou", "animation", "pochette"] },
  { id: "scenes", label: "Scènes", summary: "vidéos libres à télécharger", keywords: ["scene", "video", "bibliotheque", "telecharger", "licence", "nature", "paysage", "pixabay", "wikimedia"] },
  { id: "typography", label: "Typographie", summary: "polices, taille, épaisseur", keywords: ["police", "font", "texte", "taille", "paroles", "titres", "interligne", "espacement"] },
  { id: "audio", label: "Audio", summary: "égaliseur, sortie, préamplification", keywords: ["eq", "egaliseur", "basses", "aigus", "casque", "enceinte", "sortie", "peripherique"] },
  { id: "visualizer", label: "Visualiseur", summary: "style, intensité, couleurs", keywords: ["visualiseur", "barres", "onde", "spectre", "vumetre", "particules", "animation"] },
  { id: "library", label: "Bibliothèque", summary: "dossiers de musique, informations manquantes", keywords: ["dossier", "musique", "scan", "analyser"] },
  { id: "cleanup", label: "Nettoyage", summary: "titres génériques, doublons", keywords: ["nettoyer", "menage", "generique", "double"] },
  { id: "downloads", label: "Téléchargements", summary: "destination, seuil de qualité, yt-dlp", keywords: ["telechargement", "qualite", "seuil", "destination", "yt-dlp", "soundcloud", "8d"] },
  { id: "help", label: "Aide", summary: "niveau des explications", keywords: ["aide", "explication", "debutant", "avance", "info"] },
  { id: "about", label: "À propos", summary: "version, mises à jour, données", keywords: ["version", "mise a jour", "update", "donnees", "portable"] },
] as const;

export type SettingsTab = (typeof TABS)[number]["id"];

export interface Entry {
  tab: SettingsTab;
  label: string;
  keywords: readonly string[];
  /** `id` of the control to scroll to and highlight, when the entry is one control. */
  target?: string;
}

const control = (tab: SettingsTab, label: string, keywords: string[], target?: string): Entry => ({ tab, label, keywords, target });

/** Each screen, then the controls worth finding by name. */
export const ENTRIES: readonly Entry[] = [
  ...TABS.map((t): Entry => ({ tab: t.id, label: `${t.label} : ${t.summary}`, keywords: t.keywords })),
  control("appearance", "Profil de rendu (Économie, Équilibré, Immersif)", ["performance", "economie", "equilibre", "immersif", "lent", "ralentit", "charge", "effets"], "perf-profile"),
  control("appearance", "Créer, importer ou exporter un thème", ["dupliquer", "modifier", "editeur", "partager"]),
  control("appearance", "Laisser le thème choisir la disposition et le visualiseur", ["suivre", "accueil", "immersif", "zones"]),
  control("appearance", "Disposition de la fenêtre (classique, panneaux flottants ou Ondify)", ["architecture", "panneaux", "barre laterale", "rail", "pilule", "coquille", "ondify"], "shell-layout"),
  control("appearance", "Pochettes générées pour les morceaux sans image", ["pochette", "cover", "image", "generee", "absente"], "gen-covers"),
  control("appearance", "Afficher ou masquer les commandes de disposition du mode immersif", ["cacher", "boutons", "zones", "disposition par defaut", "plein ecran"], "immersive-tools"),
  control("background", "Ajouter une image ou une vidéo en arrière-plan", ["photo", "mp4", "webm", "personnel"]),
  control("background", "Effets : vidéos, animations, flou des panneaux", ["desactiver", "verre", "transparence"]),
  control("scenes", "Clé Pixabay pour chercher d'autres vidéos", ["api", "recherche", "cle"]),
  control("typography", "Taille du texte", ["grand", "petit", "lisible", "zoom"], "typo-size"),
  control("typography", "Épaisseur du texte", ["gras", "fin", "graisse"], "typo-weight"),
  control("typography", "Espacement des lettres", ["approche", "serre"], "typo-spacing"),
  control("typography", "Hauteur de ligne", ["aere"], "typo-line"),
  control("typography", "Ajouter une police installée", ["autre", "nom"], "typo-other"),
  control("audio", "Graves", ["basses", "bass", "shelf"], "eq-bass"),
  control("audio", "Aigus", ["treble", "brillance", "shelf"], "eq-treble"),
  control("audio", "Normaliser le volume (ReplayGain)", ["sonie", "lufs", "niveau", "meme volume", "fort", "r128"], "audio-normalize"),
  control("visualizer", "Style du visualiseur", ["celui du theme", "minimaliste", "holographique", "cercle"], "viz-style"),
  control("visualizer", "Niveau de détail du visualiseur", ["qualite", "leger"], "viz-detail"),
  control("visualizer", "Couleurs du visualiseur", ["degrade", "deux couleurs", "pochette"], "viz-colors"),
  control("library", "Compléter en ligne l'album, l'année et la pochette", ["musicbrainz", "metadonnees", "manquant", "inconnu", "jaquette", "enrichir"], "library-enrich"),
  control("cleanup", "Repérer les titres génériques (AUD, Track 01, Sans titre)", ["inconnu", "untitled", "corriger", "tags", "renommer"], "cleanup-titles"),
  control("cleanup", "Rechercher les doublons", ["meme titre", "copie", "identique", "version", "corbeille", "supprimer"], "cleanup-dupes"),
  control("downloads", "Seuil minimal de qualité", ["kbps", "debit", "refuser"], "floor"),
  control("downloads", "Téléchargements simultanés", ["parallele", "en meme temps"], "par"),
  control("downloads", "Versions comparées par recherche", ["candidats", "resultats"], "cand"),
  control("help", "Niveau des explications", ["intermediaire", "detail"], "help-level"),
  control("about", "Rechercher une mise à jour de Myvibes", ["nouvelle version", "installer"]),
  control("about", "Afficher le journal (erreurs, fichiers illisibles)", ["log", "logs", "erreur", "plantage", "crash", "diagnostic", "envoyer", "illisible"], "show-log"),
];

/** Lower case, accents removed: how two spellings of a word are compared. */
export const plain = (s: string) => s.normalize("NFD").replace(/[̀-ͯ]/g, "").toLowerCase();

/** Entries where every word of the query appears (accents and case ignored). */
export function searchSettings(query: string): Entry[] {
  const words = plain(query).split(/\s+/).filter(Boolean);
  if (!words.length) return [];
  return ENTRIES.filter((e) => {
    const text = plain([e.label, ...e.keywords].join(" "));
    return words.every((w) => text.includes(w));
  });
}

/** How many tabs fit in the row; when not all do, room is kept for the overflow button. */
export function fitCount(rowWidth: number, tabWidth: number, moreWidth: number, total: number): number {
  if (!rowWidth || !tabWidth || total * tabWidth <= rowWidth) return total;
  return Math.max(1, Math.floor((rowWidth - moreWidth) / tabWidth));
}

/** The first `count` tabs; the open one takes the last place when it would be hidden. */
export function shownTabs(active: SettingsTab, count: number) {
  const first = TABS.slice(0, count);
  if (first.some((t) => t.id === active)) return first;
  return [...first.slice(0, -1), TABS.find((t) => t.id === active)!];
}

type Key = string | { key: string; ctrlKey?: boolean; shiftKey?: boolean; altKey?: boolean; metaKey?: boolean };

/**
 * Arrow keys, Home and End in a row of `count` stops (wrapping); null for any other key, and for a
 * key pressed with a modifier (Ctrl+→ and Maj+→ are playback shortcuts).
 */
export function moveFocus(index: number, pressed: Key, count: number): number | null {
  const e = typeof pressed === "string" ? { key: pressed } : pressed;
  if (e.ctrlKey || e.shiftKey || e.altKey || e.metaKey) return null;
  const key = e.key;
  if (key === "ArrowRight") return (index + 1) % count;
  if (key === "ArrowLeft") return (index + count - 1) % count;
  if (key === "Home") return 0;
  if (key === "End") return count - 1;
  return null;
}
