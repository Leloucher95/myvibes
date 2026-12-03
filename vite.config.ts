/// <reference types="vitest/config" />
import { defineConfig } from "vite";
import { svelte } from "@sveltejs/vite-plugin-svelte";

export default defineConfig({
  root: "ui",
  plugins: [svelte({ configFile: "../svelte.config.js" })],
  clearScreen: false,
  server: { port: 5173, strictPort: true, watch: { ignored: ["**/src-tauri/**"] } },
  build: { outDir: "../dist", emptyOutDir: true, target: "es2022" },
  // css: tests read the stylesheets of ui/src/lib/tokens (default colours, universes) as text.
  test: { root: ".", include: ["ui/src/**/*.test.ts"], css: true },
});
