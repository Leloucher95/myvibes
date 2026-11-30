import { formatBytes } from "./format";

/** Source and licence of a downloaded scene (Rust `scenes::Credit`). */
export interface Credit { source: string; author: string; license: string; licenseUrl: string; pageUrl: string }

/** A scene offered for download: bundled catalogue or search hit (Rust `scenes::RemoteScene`, without its address). */
export interface RemoteScene {
  id: string;
  name: string;
  category: string | null;
  author: string;
  license: string;
  licenseUrl: string;
  pageUrl: string;
  posterUrl: string;
  height: number;
  size: number;
  duration: number;
  source: string;
  installed: boolean;
}

/** The categories of the scene library; `query` is what a Pixabay search uses (its index is in English). */
export const CATEGORIES = [
  { id: "nature", label: "Nature", query: "nature landscape" },
  { id: "forets", label: "Forêts et jungles", query: "forest jungle" },
  { id: "cascades", label: "Cascades et rivières", query: "waterfall river" },
  { id: "oceans", label: "Océans et fonds marins", query: "ocean underwater" },
  { id: "montagnes", label: "Montagnes et paysages", query: "mountains landscape" },
  { id: "pluie", label: "Pluie et orages", query: "rain storm" },
  { id: "ciels", label: "Ciels et espace", query: "sky stars space" },
  { id: "fantasy", label: "Magie et Fantasy", query: "fantasy magic" },
  { id: "feerique", label: "Mondes féeriques", query: "fairy tale forest" },
  { id: "cyberpunk", label: "Cyberpunk", query: "cyberpunk neon city" },
  { id: "futuriste", label: "Futuriste", query: "futuristic technology" },
  { id: "gaming", label: "Gaming", query: "gaming background" },
  { id: "anime", label: "Animé", query: "anime background" },
  { id: "retro", label: "Rétro et synthwave", query: "retro synthwave" },
  { id: "abstrait", label: "Abstrait", query: "abstract loop" },
  { id: "amoled", label: "AMOLED", query: "black background particles" },
  { id: "villes", label: "Villes et paysages cinématiques", query: "city night cinematic" },
] as const;

const LICENSES: Record<string, string> = { "Public domain": "Domaine public" };
export const licenseLabel = (l: string) => LICENSES[l] ?? l;

/** « Wikimedia Commons · BLM Oregon & Washington · Domaine public ». */
export const creditLine = (c: Pick<Credit, "source" | "author" | "license"> | null | undefined) =>
  c ? [c.source, c.author, licenseLabel(c.license)].filter(Boolean).join(" · ") : "";

/** « 1080p · 12 s · 15,6 Mo »: only what is known. */
export const sizeLine = (r: Pick<RemoteScene, "height" | "duration" | "size">) =>
  [r.height > 0 ? `${r.height}p` : "", r.duration > 0 ? `${r.duration} s` : "", formatBytes(r.size)].filter(Boolean).join(" · ");

export const inCategory = <T extends { category: string | null }>(scenes: T[], id: string | null) => (id ? scenes.filter((s) => s.category === id) : scenes);

/** Catalogue posters ship with the app; a search hit shows the source's own thumbnail. */
export function posterOf(r: Pick<RemoteScene, "id" | "posterUrl">): string | null {
  return r.id.startsWith("commons:") ? `/scenes/${r.id.slice("commons:".length)}.jpg` : r.posterUrl || null;
}

/** Folder (and local scene id) a remote scene is installed under. */
export const localId = (remoteId: string) => remoteId.replace(":", "-");
