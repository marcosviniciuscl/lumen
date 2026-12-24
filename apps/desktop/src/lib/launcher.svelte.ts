// Estado do launcher (instalação e atualização automática), o mesmo em toda a
// tela do operador: o botão Atualizar do cabeçalho e Configurações › Geral.
import { api, onLauncher, NO_UPDATE, type LauncherInfo } from "./api";

class Launcher {
  info = $state<LauncherInfo>({
    supervised: false,
    install: { state: "none", path: "", installed: "" },
    update: NO_UPDATE,
  });
  #started = false;

  init() {
    if (this.#started) return;
    this.#started = true;
    api
      .launcherInfo()
      .then((i) => (this.info = i))
      .catch(() => {});
    void onLauncher((i) => (this.info = i));
  }
}

export const launcher = new Launcher();

/** Bytes → "310 MB". */
export function mb(bytes: number): string {
  return `${Math.max(1, Math.round(bytes / 1_000_000))} MB`;
}
