import { defineConfig, type Plugin } from "vite";
import { svelte } from "@sveltejs/vite-plugin-svelte";

// Porta fixa: o Tauri abre esta URL em modo de desenvolvimento.
// O WebKit pede o estilo de um componente antes do componente. Sem o componente compilado, o Vite
// entrega o arquivo .svelte cru no lugar do CSS e continua assim: a janela abre sem estilo.
const styleAfterComponent: Plugin = {
  name: "lumen-estilo-depois-do-componente",
  configureServer(server) {
    server.middlewares.use(async (req, _res, next) => {
      const [path, query] = (req.url ?? "").split("?");
      if (query?.startsWith("svelte&type=style")) await server.transformRequest(path).catch(() => null);
      next();
    });
  },
};

export default defineConfig({
  plugins: [styleAfterComponent, svelte()],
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
