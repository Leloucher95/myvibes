import { fileSrc } from "./api";
import { tintFrom } from "./color";

/**
 * Writes `--cover-tint` from the cover that plays: a halo or the progress bar leans towards it
 * (`--accent-live`, tokens.css), the theme stays itself. Without a cover, with one that gives no
 * colour, or if its pixels cannot be read, the property is removed and the theme's accent is back.
 * Returns what cancels a reading still in flight.
 */
export function trackCoverTint(path: string | null | undefined, root: { setProperty(k: string, v: string): void; removeProperty(k: string): void } = document.documentElement.style): () => void {
  const src = fileSrc(path);
  const clear = () => root.removeProperty("--cover-tint");
  if (!src) return (clear(), () => {});
  const img = new Image();
  img.crossOrigin = "anonymous"; // the pixels are read back: without it a local file taints the canvas
  img.onload = () => {
    try {
      const canvas = document.createElement("canvas");
      canvas.width = canvas.height = 16; // a hue, not a picture: 256 pixels are enough
      const ctx = canvas.getContext("2d", { willReadFrequently: true })!;
      ctx.drawImage(img, 0, 0, 16, 16);
      const tint = tintFrom(ctx.getImageData(0, 0, 16, 16).data);
      if (tint) root.setProperty("--cover-tint", tint);
      else clear();
    } catch {
      clear();
    }
  };
  img.onerror = clear;
  img.src = src;
  return () => {
    img.onload = img.onerror = null;
  };
}
