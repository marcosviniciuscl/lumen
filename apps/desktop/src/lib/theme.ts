// Tema da tela do operador. O telão nunca muda: o que vai para o projetor
// não depende da aparência escolhida aqui.
import type { Theme } from "./api";

const KEY = "lumen-theme";
const media = typeof matchMedia !== "undefined" ? matchMedia("(prefers-color-scheme: light)") : null;
let current: Theme = "dark";

function resolve(t: Theme): "dark" | "light" {
  return t === "system" ? (media?.matches ? "light" : "dark") : t;
}

/** Aplica o tema na hora e lembra dele para a próxima abertura (sem piscar). */
export function applyTheme(t: Theme) {
  current = t;
  document.documentElement.dataset.theme = resolve(t);
  try {
    localStorage.setItem(KEY, t);
  } catch {
    /* sem armazenamento: só não lembra */
  }
}

// No modo automático, acompanha a troca de tema do sistema.
media?.addEventListener("change", () => current === "system" && applyTheme("system"));
