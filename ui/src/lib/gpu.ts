/**
 * Whether a GPU name, as WebGL reports it, is graphics built into the processor (or no real GPU
 * at all): those share the memory and the heat budget of the processor, so heavy effects are
 * held back on them. A dedicated card, even a mobile one, is not.
 */
export function isIntegratedGpu(name: string): boolean {
  if (!name) return true;
  if (/intel|uhd|hd graphics|iris|microsoft basic/i.test(name)) return true;
  if (!/radeon/i.test(name)) return false;
  return (
    /radeon(\s*\(tm\))?\s+graphics/i.test(name) || // Ryzen 4000 and later: no model name
    /vega\s+(3|6|7|8|9|10|11)\b/i.test(name) || // Ryzen 2000/3000 (RX Vega 56 and 64 are cards)
    /radeon(\s*\(tm\))?\s+\d{3}M\b/i.test(name) || // 610M … 890M
    /\bR[2-7]\s+graphics/i.test(name) || // A-series processors
    /\bHD\s+\d{4}[DG]\b/i.test(name) // older A-series processors
  );
}
