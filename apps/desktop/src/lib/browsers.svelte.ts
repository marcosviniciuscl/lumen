// Páginas do navegador embutido (fonte "Navegador"), para as Cenas e o Ao
// vivo. A lista vem do programa (`browser.rs`) e se atualiza sozinha.
import { api, inTauri, onBrowser, onBrowserError, type BrowserInfo, type BrowserList } from "./api";
import { live } from "./live.svelte";

class Browsers {
  list = $state<BrowserList | null>(null);
  private started = false;

  start() {
    if (this.started) return;
    this.started = true;
    void this.load();
    if (!inTauri) return;
    void onBrowser((l) => (this.list = l));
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
