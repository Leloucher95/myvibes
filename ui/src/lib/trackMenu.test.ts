import { describe, expect, it } from "vitest";
import { addedMessage, keepsNativeMenu, nextSlot } from "./trackMenu";

describe("nextSlot", () => {
  // Same arithmetic as `Queue::move_item` in Rust: the row is taken out, then put back at the slot.
  const move = (list: string[], from: number, to: number) => {
    const out = [...list];
    out.splice(to, 0, ...out.splice(from, 1));
    return out;
  };

  it("puts a later row right after the current one", () => {
    expect(move(["a", "CUR", "c", "d"], 3, nextSlot(3, 1))).toEqual(["a", "CUR", "d", "c"]);
  });

  it("puts an already played row right after the current one", () => {
    expect(move(["a", "b", "CUR", "d"], 0, nextSlot(0, 2))).toEqual(["b", "CUR", "a", "d"]);
  });
});

describe("addedMessage", () => {
  it("says when the track was already in the playlist", () => {
    expect(addedMessage("Soirée", 1)).toBe("Ajouté à « Soirée ».");
    expect(addedMessage("Soirée", 0)).toBe("Déjà dans « Soirée ».");
  });

  it("counts what entered when a whole album was asked", () => {
    expect(addedMessage("Soirée", 9, 12)).toBe("9 titre(s) ajouté(s) à « Soirée ».");
    expect(addedMessage("Soirée", 0, 12)).toBe("Déjà dans « Soirée ».");
  });
});

describe("keepsNativeMenu", () => {
  it("keeps copy and paste where text is typed", () => {
    expect(keepsNativeMenu({ tagName: "INPUT", type: "text" })).toBe(true);
    expect(keepsNativeMenu({ tagName: "INPUT", type: "search" })).toBe(true);
    expect(keepsNativeMenu({ tagName: "TEXTAREA" })).toBe(true);
    expect(keepsNativeMenu({ tagName: "DIV", isContentEditable: true })).toBe(true);
  });

  it("shows no browser menu anywhere else", () => {
    expect(keepsNativeMenu(null)).toBe(false);
    expect(keepsNativeMenu({ tagName: "DIV" })).toBe(false);
    expect(keepsNativeMenu({ tagName: "INPUT", type: "range" })).toBe(false);
    expect(keepsNativeMenu({ tagName: "INPUT", type: "checkbox" })).toBe(false);
    expect(keepsNativeMenu({ tagName: "BUTTON", type: "submit" })).toBe(false);
  });
});
