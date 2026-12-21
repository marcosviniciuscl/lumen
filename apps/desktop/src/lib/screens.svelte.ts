// Saídas configuradas e quais estão abertas, compartilhado entre componentes.
import { api, onOutputs, onScreens, type OutputConfig } from "./api";

class Screens {
  list = $state<OutputConfig[]>([]);
  open = $state<string[]>([]);
  private started = false;

  /** Carrega uma vez e passa a ouvir mudanças. */
  init() {
    if (this.started) return;
    this.started = true;
    const refreshOpen = () => api.openScreens().then((o) => (this.open = o)).catch(() => {});
    api.getOutputs().then((l) => (this.list = l)).catch(() => {});
    refreshOpen();
    onOutputs((l) => (this.list = l));
    onScreens(refreshOpen);
  }

  get(id: string) {
    return this.list.find((o) => o.id === id) ?? null;
  }

  async save(list: OutputConfig[]) {
    this.list = await api.setOutputs(list);
  }
}

export const screens = new Screens();

export const roleLabel: Record<string, string> = {
  presentation: "Apresentação",
  preacher: "Pregador",
  technical: "Técnico",
};
