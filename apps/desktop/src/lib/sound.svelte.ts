// Saída de som (Configurações › Vídeos e imagens). Com a libmpv, o programa
// toca a música e o som do vídeo quando o telão principal não toca
// (src-tauri/src/sound.rs). Sem ela (e na demonstração), a interface toca.
import { api, inTauri, type AudioDevice } from "./api";

class Sound {
  /** O programa toca o som (há libmpv). */
  available = $state(false);
  /** Já perguntou ao programa (antes disso, `available` ainda não vale). */
  checked = $state(false);
  devices = $state<AudioDevice[]>([]);
  private started = false;

  init() {
    if (this.started) return;
    this.started = true;
    void this.refresh();
  }

  /** Lê de novo (aparelho ligado depois, como o HDMI do telão). */
  async refresh() {
    if (!inTauri) return;
    try {
      const i = await api.soundInfo();
      this.available = i.available;
      this.devices = i.devices;
    } catch {
      this.available = false;
    }
    this.checked = true;
  }
}

export const sound = new Sound();
