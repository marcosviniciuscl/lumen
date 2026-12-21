// Estado da tela de Configurações que vale para todas as páginas.
import { tick } from "svelte";
import { rowId, type PageId } from "../../settings";

const ADV_KEY = "lumen-settings-advanced";

class SettingsUi {
  /** Mostra as opções marcadas como avançadas (em roxo). */
  advanced = $state(localStorage.getItem(ADV_KEY) === "1");
  page = $state<PageId>("text");
  /** Configuração achada pela busca: aparece destacada (mesmo se avançada). */
  flash = $state<string | null>(null);
  private timer: ReturnType<typeof setTimeout> | undefined;

  setAdvanced(on: boolean) {
    this.advanced = on;
    localStorage.setItem(ADV_KEY, on ? "1" : "0");
  }

  /** Abre a página e rola até a configuração. */
  async reveal(page: PageId, label: string) {
    this.page = page;
    const id = rowId(label);
    this.flash = id;
    await tick();
    await tick();
    document.getElementById(id)?.scrollIntoView({ block: "center", behavior: "smooth" });
    clearTimeout(this.timer);
    this.timer = setTimeout(() => (this.flash = null), 2600);
  }
}

export const sui = new SettingsUi();
