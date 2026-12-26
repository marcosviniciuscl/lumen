// Proteção da tela (src-tauri/src/webview_guard.rs). Se a página caiu de novo
// logo depois de abrir, ela abre sem tocar vídeo nem som (fica a miniatura) até
// fechar o Lumen. E dá sinal de vida, para o Lumen saber quando ela travou.
import { api, inTauri } from "./api";

class Recovery {
  /** Sem `<video>`/`<audio>` nesta tela. */
  safe = $state(false);
}

export const recovery = new Recovery();

let started = false;

/** Chamar ao abrir a janela, antes de desenhar a mídia. */
export async function initRecovery() {
  if (!inTauri || started) return;
  started = true;
  recovery.safe = (await api.uiRecovery().catch(() => ({ safe: false }))).safe;
  setInterval(() => void api.uiAlive().catch(() => {}), 3000);
}

/** Erro para quem ia criar um vídeo ou som na tela no modo seguro. */
export function refuseMedia() {
  if (recovery.safe) throw new Error("vídeo e som parados nesta tela (ela caiu duas vezes seguidas)");
}
