// Páginas do navegador embutido (fonte "Navegador"), para as Cenas e o Ao
// vivo. A lista vem do programa (`browser.rs`) e se atualiza sozinha.
import { api, inTauri, onBrowser, onBrowserCursor, onBrowserError, onBrowserMenu, type BrowserInfo, type BrowserList, type BrowserMenu } from "./api";
import { live } from "./live.svelte";

class Browsers {
  list = $state<BrowserList | null>(null);
  /** O cursor de cada página (nome do CSS). */
  cursors = $state<Record<string, string>>({});
  /** Quem está mexendo na página mostra as opções do botão direito. */
  onmenu: ((m: BrowserMenu) => void) | null = null;
  private started = false;

  start() {
    if (this.started) return;
    this.started = true;
    void this.load();
    if (!inTauri) return;
    void onBrowser((l) => (this.list = l));
    void onBrowserCursor((e) => (this.cursors[e.id] = e.cursor));
    void onBrowserMenu((m) => this.onmenu?.(m));
    void onBrowserError((e) => live.showError(e.message));
  }

  async load() {
    try {
      this.list = await api.browserList();
    } catch {
      // Pela rede o navegador não existe (é deste computador).
    }
  }

  byCamera(id: string): BrowserInfo | null {
    return this.list?.sources.find((s) => s.camera === id) ?? null;
  }
}

export const browsers = new Browsers();
