/** Setting key of a track's lyrics offset (seconds, positive = lyrics shown later). */
export const offsetKey = (artist: string, title: string) => `lyrics.offset.${artist.toLowerCase()}|${title.toLowerCase()}`;

/**
 * Index of the line to highlight: the last one whose time (shifted by the user's offset) has
 * come, a little early (`lead`) so it reads in time with the voice. -1 before the first line.
 */
export function activeLine(times: number[], position: number, offset: number, lead = 0.15): number {
  let i = -1;
  for (let k = 0; k < times.length && times[k] + offset <= position + lead; k++) i = k;
  return i;
}
