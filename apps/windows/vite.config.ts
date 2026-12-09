import { defineConfig } from "vite";
import { svelte } from "@sveltejs/vite-plugin-svelte";

export default defineConfig({
  plugins: [svelte()],
  clearScreen: false,
  // Le dictionnaire des traductions (i18n/strings.json) est partagé avec Android : hors du dossier.
  server: { port: 1420, strictPort: true, fs: { allow: ["../.."] } },
  build: { target: "es2022", sourcemap: false },
});
