import { describe, expect, it } from "vitest";
import { go, nav, openLibrary, searchLibrary } from "./nav.svelte";

describe("navigation", () => {
  it("opens the library from a search typed anywhere, and keeps typing there", () => {
    go("home");
    searchLibrary("n");
    expect([nav.view, nav.libraryQuery]).toEqual(["library", "n"]);
    searchLibrary("no");
    expect([nav.view, nav.libraryQuery]).toEqual(["library", "no"]);
  });

  it("searches the whole library even when an artist's page is open", () => {
    openLibrary({ title: "8lanco", sub: "Artiste", filter: { artist: "8lanco" } });
    searchLibrary("khalid");
    expect([nav.view, nav.libraryDetail, nav.libraryQuery]).toEqual(["library", null, "khalid"]);
  });

  it("opens an artist's page, and any view on its first page with no search", () => {
    openLibrary({ title: "Kiro", sub: "Artiste", filter: { artist: "Kiro" } });
    expect([nav.view, nav.libraryDetail?.title]).toEqual(["library", "Kiro"]);
    nav.libraryQuery = "x";
    go("library");
    expect([nav.libraryDetail, nav.libraryQuery]).toEqual([null, ""]);
  });
});
