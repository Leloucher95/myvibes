import { mount } from "svelte";
import "./lib/tokens/tokens.css";
import "./lib/tokens/materials.css";
import "./lib/tokens/universes.css";
import "./app.css";
import App from "./App.svelte";
import Mini from "./Mini.svelte";
import { quietNativeMenu } from "./lib/trackMenu";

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
