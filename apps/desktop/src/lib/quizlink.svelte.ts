// QR da página de votação do quiz, para o telão. No computador vem do Tauri
// (endereço na rede); numa tela pela rede, do próprio servidor.
import { api, inNet, inTauri } from "./api";

class QuizLink {
  qr = $state<string | null>(null);
  url = $state<string | null>(null);
  private loaded = false;

  load() {
    if (this.loaded) return;
    this.loaded = true;
    if (inTauri) {
      api.quizLink().then((l) => { this.qr = l.qr; this.url = l.url; }).catch(() => (this.loaded = false));
    } else if (inNet) {
      this.url = `${location.origin}/quiz`;
      fetch("/quiz/qr.svg").then((r) => r.text()).then((t) => (this.qr = t)).catch(() => (this.loaded = false));
    }
  }
}

export const quizLink = new QuizLink();
