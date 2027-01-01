// Estado ao vivo compartilhado por todos os componentes da janela.
import { initMedia } from "./media";
import { net } from "./net";
import { api, inNet, onGeneral, onPerf, onState, type Command, type GeneralSettings, type LiveState } from "./api";
import { elog } from "./debug";
import { forProfile, type PerfSettings } from "./perf";
import { normalizeGeneral } from "./settings";
import { notices } from "./notices.svelte";
import { splashAfter } from "./splash";

class Live {
  state = $state<LiveState | null>(null);
  error = $state<string | null>(null);
  /** Aviso bom (ex.: chegou arquivo do celular). */
  info = $state<string | null>(null);
  private infoTimer: ReturnType<typeof setTimeout> | undefined;
  /** Perfil de desempenho em uso (até o assistente rodar, o equilibrado). */
  perf = $state<PerfSettings>(forProfile("balanced"));
  general = $state<GeneralSettings | null>(null);
  /** O assistente inicial ainda não foi concluído neste computador. */
  needsSetup = $state(false);
  private errorTimer: ReturnType<typeof setTimeout> | undefined;

  async init() {
    // Tela pela rede reconectou: o Lumen pode ter reiniciado (a contagem de
    // revisões recomeça), então o primeiro estado vale de qualquer jeito.
    let fresh = false;
    if (inNet) net.on("status", (online) => (fresh ||= online));
    await onState((s) => {
      // Ignora mensagens fora de ordem.
      if (fresh || !this.state || s.revision >= this.state.revision) this.state = s;
      fresh = false;
    });
    await onPerf((p) => (this.perf = { ...forProfile("balanced"), ...p }));
    await onGeneral((g) => {
      this.general = normalizeGeneral(g);
      this.needsSetup = !g.setup_done;
    });
    const [state, [perf, general]] = await Promise.all([
      splashAfter("state", api.getState()),
      splashAfter("settings", Promise.all([api.getPerf(), api.getGeneral()])),
      splashAfter("media", initMedia()),
    ]);
    this.state = state;
    if (perf) this.perf = { ...forProfile("balanced"), ...perf };
    this.general = normalizeGeneral(general);
    this.needsSetup = !general.setup_done || !perf;
  }

  /** Salva configurações; as outras janelas recebem por evento. */
  async saveSettings(general: GeneralSettings, perf: PerfSettings) {
    await api.setPerf(perf);
    await api.setGeneral(general);
    this.perf = perf;
    this.general = general;
    this.needsSetup = !general.setup_done;
  }

  /** Muda uma configuração geral na hora (ex.: mostrar a ordem do culto). */
  async patchGeneral(patch: Partial<GeneralSettings>) {
    if (!this.general) return;
    const g = { ...this.general, ...patch };
    this.general = g;
    try {
      await api.setGeneral(g);
    } catch (e) {
      this.showError(e instanceof Error ? e.message : String(e));
    }
  }

  /** Envia um comando; erros aparecem num aviso discreto. */
  async send(cmd: Command) {
    try {
      await api.apply(cmd);
    } catch (e) {
      this.showError(e instanceof Error ? e.message : String(e));
    }
  }

  showError(msg: string) {
    // O operador viu um erro: vai ao registro mesmo com a depuração desligada,
    // e fica na central de notificações.
    elog("aviso de erro mostrado", msg);
    notices.record("error", "error", msg);
    this.toast(msg, true);
  }

  /** Só o balão (a notificação já foi guardada). */
  toast(msg: string, error = false) {
    if (!error) return this.showInfo(msg);
    this.error = msg;
    clearTimeout(this.errorTimer);
    this.errorTimer = setTimeout(() => (this.error = null), 4000);
  }

  showInfo(msg: string) {
    this.info = msg;
    clearTimeout(this.infoTimer);
    this.infoTimer = setTimeout(() => (this.info = null), 4000);
  }

  item(id: string | undefined | null) {
    return this.state?.service.items.find((i) => i.id === id) ?? null;
  }
}

export const live = new Live();
