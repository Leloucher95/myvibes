// The galleries of the Futuriste immersive mode: a fixed number of slots travel along a path from
// behind the central frame to the edge of the screen, then start again with the next card of the pool.

/** a1, b1, a2, b2… then what is left of the longer list. */
export function interleave<A, B>(a: A[], b: B[]): (A | B)[] {
  const out: (A | B)[] = [];
  for (let i = 0; i < Math.max(a.length, b.length); i++) {
    if (i < a.length) out.push(a[i]);
    if (i < b.length) out.push(b[i]);
  }
  return out;
}

const mod = (v: number, n: number) => ((v % n) + n) % n;

/**
 * Where slot `k` is once the gallery has travelled `pos` steps: `u` in [0, slots) counts from the
 * outer end (0) to the inner end, behind the frame; `turns` is how many times it has gone round.
 */
export function slotAt(k: number, pos: number, slots: number): { u: number; turns: number } {
  const raw = k - pos;
  const u = mod(raw, slots);
  return { u, turns: Math.round((u - raw) / slots) };
}

/** The card of the pool a slot shows on a given turn (-1: empty pool). */
slotAt.card = (k: number, turns: number, slots: number, poolSize: number): number => (poolSize > 0 ? mod(k + turns * slots, poolSize) : -1);
