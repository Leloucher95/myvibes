import { mount } from "svelte";
// Sable's typeface, shipped with the app (OFL-1.1): no font is fetched from the network.
import "@fontsource-variable/manrope";
import "./lib/tokens/tokens.css";
import "./lib/tokens/materials.css";
import "./lib/tokens/universes.css";
import "./lib/tokens/gencover.css";
import "./app.css";
import App from "./App.svelte";
import Mini from "./Mini.svelte";
import { quietNativeMenu } from "./lib/trackMenu";
import { error as logError } from "@tauri-apps/plugin-log";

// What breaks in the interface goes to the same log file as the engine (Réglages › À propos shows it).
// Capped: an error repeated on every frame must not fill the file.
let logged = 0;
function report(what: string) {
  if (logged++ < 30) logError(`[ui${new URLSearchParams(location.search).has("mini") ? ":mini" : ""}] ${what}`.slice(0, 2000)).catch(() => {});
}
addEventListener("error", (e) => report(`${e.message} (${e.filename}:${e.lineno}:${e.colno})${e.error?.stack ? `
${e.error.stack}` : ""}`));
addEventListener("unhandledrejection", (e) => report(`promesse rejetée : ${e.reason?.stack ?? e.reason}`));

const isMini = new URLSearchParams(location.search).has("mini");

// A desktop application, not a web page: right click shows our menus, or nothing.
quietNativeMenu();

async function start() {
  // Browser preview of the UI with sample data; stripped from production builds.
  if (import.meta.env.DEV && !("__TAURI_INTERNALS__" in window && "invoke" in (window as any).__TAURI_INTERNALS__)) {
    (await import("./lib/devMock")).installDevMock();
  }
  mount(isMini ? Mini : App, { target: document.getElementById("app")! });
}

start();
