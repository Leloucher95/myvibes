import { frostPath, type FrostRect } from "./glass";

/** Outline of the large panels, in window coordinates: the blurred background is shown inside it. */
export const frost = $state({ path: "" });

const panels = new Map<HTMLElement, boolean>();
let observer: ResizeObserver | undefined;
let queued = false;

function rect(el: HTMLElement): FrostRect {
  const b = el.getBoundingClientRect();
  const s = getComputedStyle(el);
  const px = (v: string) => parseFloat(v) || 0;
  return {
    x: b.left,
    y: b.top,
    w: b.width,
    h: b.height,
    r: [px(s.borderTopLeftRadius), px(s.borderTopRightRadius), px(s.borderBottomRightRadius), px(s.borderBottomLeftRadius)],
  };
}

function measure() {
  queued = false;
  frost.path = frostPath([...panels].filter(([, on]) => on).map(([el]) => rect(el)));
}

/** Measures again on the next frame (a panel moved, appeared, changed shape). */
export function remeasure() {
  if (queued) return;
  queued = true;
  requestAnimationFrame(measure);
}

/**
 * Svelte action for every panel wider than 400 px: such a panel never uses `backdrop-filter`
 * (one pass per panel over a large area is what makes an integrated GPU struggle). `on = false`
 * for a panel that has no surface of its own at the moment.
 */
export function frosted(el: HTMLElement, on = true) {
  if (!observer) {
    observer = new ResizeObserver(remeasure);
    addEventListener("resize", remeasure);
  }
  const set = (value: boolean) => {
    panels.set(el, value);
    el.toggleAttribute("data-frost", value);
    remeasure();
  };
  observer.observe(el);
  set(on);
  return {
    update: set,
    destroy() {
      panels.delete(el);
      observer?.unobserve(el);
      remeasure();
    },
  };
}
