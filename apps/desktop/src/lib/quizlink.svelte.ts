// QR e endereço da página de votação do quiz, para o telão, e o link público (túnel da
// Cloudflare). No computador vem do Tauri (o link público, se ligado; senão o endereço na rede)
// e muda junto com o túnel; numa tela pela rede, do próprio servidor (/quiz/link), conferido de
// tempos em tempos.
import { api, inNet, inTauri, onQuizTunnel, type TunnelStatus } from "./api";

class QuizLink {
  qr = $state<string | null>(null);
  url = $state<string | null>(null);
  tunnel = $state<TunnelStatus>({ state: "off", url: null, error: null });
  /** Numa tela pela rede: o servidor disse que o link público está sendo criado. */
  private netPreparing = $state(false);
  private loaded = false;
  private watching = false;

  private fetch() {
    if (inTauri) {
      api.quizLink().then((l) => { this.qr = l.qr; this.url = l.url; }).catch(() => (this.loaded = false));
    } else if (inNet) {
      fetch("/quiz/link", { cache: "no-store" })
        .then((r) => r.json())
        .then((l: { url: string | null; qr: string | null; preparing?: boolean }) => {
          this.url = l.url;
          this.qr = l.qr;
          this.netPreparing = !!l.preparing;
        })
        .catch(() => (this.loaded = false));
    }
  }

  /** O link público está sendo criado: a sala de espera mostra "Preparando o link…" no lugar do QR. */
  get preparing() {
    return inTauri ? this.tunnel.state === "starting" : this.netPreparing;
  }

  load() {
    if (this.loaded) return;
    this.loaded = true;
    this.fetch();
    if (this.watching) return;
    this.watching = true;
    if (inTauri) {
      api.quizTunnelStatus().then((s) => (this.tunnel = s)).catch(() => {});
      void onQuizTunnel((s) => {
        this.tunnel = s;
        this.fetch();
      });
    } else if (inNet) {
      // Enquanto o link público é criado, confere a cada 2 s (o QR troca logo).
      const again = () => setTimeout(() => { this.fetch(); again(); }, this.netPreparing ? 2_000 : 15_000);
      again();
    }
  }

  /** Liga ou desliga o link público. */
  async setTunnel(on: boolean) {
    this.tunnel = { state: on ? "starting" : "off", url: null, error: null };
    try {
      this.tunnel = await api.quizTunnel(on);
    } catch (e) {
      this.tunnel = { state: "error", url: null, error: String(e) };
    }
    this.fetch();
  }
}

export const quizLink = new QuizLink();
