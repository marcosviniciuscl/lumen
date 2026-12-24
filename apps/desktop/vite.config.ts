import { defineConfig } from "vite";
import { svelte } from "@sveltejs/vite-plugin-svelte";

// Porta fixa: o Tauri abre esta URL em modo de desenvolvimento.
export default defineConfig({
  plugins: [svelte()],
  clearScreen: false,
  server: { port: 1420, strictPort: true },
  envPrefix: ["VITE_", "TAURI_"],
  build: {
    target: "es2021",
    sourcemap: false,
    // Duas páginas: a interface e a janelinha de abertura.
    rollupOptions: { input: { main: "index.html", splash: "splash.html" } },
  },
});
