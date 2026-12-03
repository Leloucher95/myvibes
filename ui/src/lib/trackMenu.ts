// What the right-click menu of a track decides without touching the page.

/** Where a row of the queue goes to play right after the current one (see `Queue::move_item`). */
export const nextSlot = (from: number, current: number) => (from < current ? current : current + 1);

/** What the user reads after asking to add `asked` tracks to a playlist, of which `added` were not in it yet. */
export const addedMessage = (name: string, added: number, asked = 1) =>
  added === 0 ? `Déjà dans « ${name} ».` : asked === 1 ? `Ajouté à « ${name} ».` : `${added} titre(s) ajouté(s) à « ${name} ».`;

const TYPED = new Set(["", "text", "search", "url", "email", "password", "number", "tel"]);

/**
 * The WebView's own right-click menu (the one of a web page) is kept only where text is typed,
 * for copy and paste. `el` is the nearest input, textarea or editable element, if any.
 */
export function keepsNativeMenu(el: { tagName: string; type?: string; isContentEditable?: boolean } | null): boolean {
  if (!el) return false;
  if (el.tagName === "TEXTAREA" || el.isContentEditable) return true;
  return el.tagName === "INPUT" && TYPED.has(el.type ?? "");
}

/** Call once per window: no browser menu on right click, except in text fields. */
export function quietNativeMenu() {
  addEventListener("contextmenu", (e) => {
    const el = e.target instanceof Element ? e.target.closest<HTMLElement>("input, textarea, [contenteditable]") : null;
    if (!keepsNativeMenu(el)) e.preventDefault();
  });
}
