// Janelinha de abertura (splash.html): a janela do operador carrega escondida e
// avisa cada parte pronta; no fim, appReady a mostra e a janelinha fecha
// (src-tauri/src/main_window.rs). As telas (telão, OBS) não participam.
import { invoke } from "@tauri-apps/api/core";
import { inTauri } from "./api";

const operator =
  inTauri && !/^#\/(output|identify|overlay)/.test(location.hash);

/** Marca uma parte como carregada ("ui", "settings", "state", "media"). */
export function splashStep(step: string) {
  if (operator) void invoke("splash_step", { step }).catch(() => {});
}

/** Marca uma parte quando a promessa terminar (com ou sem erro). */
export function splashAfter<T>(step: string, p: Promise<T>): Promise<T> {
  return p.finally(() => splashStep(step));
}

/** A tela do operador está pronta: a janela aparece. */
export function appReady() {
  if (operator) void invoke("app_ready").catch(() => {});
}
