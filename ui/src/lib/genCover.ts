import { plain } from "./settingsNav";

/** The compositions of the Sable board (`tokens/gencover.css` draws them). */
export type GenKind = "arcs" | "horizon" | "moon" | "word" | "band" | "aurora" | "sun" | "fog" | "rings" | "tide" | "dune";
const KINDS: GenKind[] = ["arcs", "horizon", "moon", "word", "band", "aurora", "sun", "fog", "rings", "tide", "dune"];

/** A cover drawn for a track without one: a composition and two of the six `--art-*` colours. */
export interface GenCover { kind: GenKind; a: number; b: number; word: string }

type Named = { title: string; artist: string; album: string };
const UNKNOWN_ALBUM = plain("Album inconnu"); // what the scan writes when the tags name none
const knownAlbum = (t: Named) => plain(t.album.trim()) !== "" && plain(t.album.trim()) !== UNKNOWN_ALBUM;

/** What a generated cover is drawn from: the album's name when there is one, whoever sings each
 *  track (its tracks and its card share their cover), else the artist and the title (tracks of no
 *  album do not all look alike). Case and accents ignored. */
export function coverSeed(t: Named): string {
  return knownAlbum(t) ? `album|${plain(t.album.trim())}` : `${plain(t.artist.trim())}|${plain(t.title.trim())}`;
}

/** The props of `<Cover>` for a track or an album: the seed, and the name the word comes from
 *  (the same one, so that an album keeps one cover). Nothing to draw without a track. */
export const coverArt = (t: Named | null | undefined): { seed?: string; title?: string } =>
  t ? { seed: coverSeed(t), title: knownAlbum(t) ? t.album : t.title } : {};

// Letters drawn about as wide as a Latin one: a word of 6 of them fits the cover at the size given.
const NARROW_WORD = /^[\p{Script=Latin}\p{Script=Greek}\p{Script=Cyrillic}]{2,6}$/u;

/** The same seed always gives the same cover (FNV-1a, 32 bits). Nothing is written anywhere. */
export function genCover(seed: string, title: string): GenCover {
  let h = 0x811c9dc5;
  for (let i = 0; i < seed.length; i++) h = Math.imul(h ^ seed.charCodeAt(i), 0x01000193) >>> 0;
  let kind = KINDS[h % KINDS.length];
  const a = 1 + ((h >>> 8) % 6);
  const b = 1 + ((a + ((h >>> 16) % 5)) % 6); // a step of 1 to 5 from `a`: never the same colour
  // A whole word of the title, never a cut one; without one, the rings instead.
  const word = kind === "word" ? (title.normalize("NFC").toLowerCase().split(/[^\p{L}]+/u).find((w) => NARROW_WORD.test(w)) ?? "") : "";
  if (kind === "word" && !word) kind = "rings";
  return { kind, a, b, word };
}
