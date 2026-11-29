import { mount } from "svelte";
import "./lib/tokens/tokens.css";
import "./app.css";
import App from "./App.svelte";
import Mini from "./Mini.svelte";

const isMini = new URLSearchParams(location.search).has("mini");

export default mount(isMini ? Mini : App, { target: document.getElementById("app")! });
