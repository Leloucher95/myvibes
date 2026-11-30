/** Centre frequencies of the two equalizer layouts (the bands that really exist in the engine). */
export const FREQS: Record<"10" | "5", number[]> = {
  "10": [31, 62, 125, 250, 500, 1000, 2000, 4000, 8000, 16000],
  "5": [60, 250, 1000, 4000, 12000],
};

// What each region of the spectrum sounds like. Indicative: it depends on the music and the equipment.
const NOTES: [number, string][] = [
  [31, "infra-graves : plus ressenties qu'entendues"],
  [62, "grondement et profondeur des basses"],
  [125, "corps et puissance des basses"],
  [250, "chaleur et épaisseur du son"],
  [500, "corps des instruments et des voix"],
  [1000, "présence générale des instruments"],
  [2000, "intelligibilité et articulation des voix"],
  [4000, "détails et netteté"],
  [8000, "brillance et définition"],
  [16000, "air et sensation d'ouverture"],
];

/** Note of the nearest described band (nearest on a logarithmic scale, as the ear hears). */
export function bandNote(freq: number): string {
  const dist = (f: number) => Math.abs(Math.log(freq / f));
  return NOTES.reduce((best, n) => (dist(n[0]) < dist(best[0]) ? n : best))[1];
}

export const bandName = (freq: number) => (freq >= 1000 ? `${freq / 1000} kHz` : `${freq} Hz`);

/** « +3,0 dB », « 0,0 dB », « −2,5 dB ». */
export const fmtDb = (v: number) => `${v > 0 ? "+" : v < 0 ? "−" : ""}${Math.abs(v).toFixed(1).replace(".", ",")} dB`;
