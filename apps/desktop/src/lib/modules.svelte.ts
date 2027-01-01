// Módulos do Lumen (prancha 04): partes que a igreja pode ligar e desligar.
// Desligar só esconde do menu; nada é apagado. Sem as cenas, o telão mostra só o que é projetado.
import { api } from "./api";
import { live } from "./live.svelte";
import { screens } from "./screens.svelte";

export type ModuleId = "scenes" | "import" | "interactive" | "remote";
export type ModuleInfo = {
  id: ModuleId;
  name: string;
  desc: string;
  icon: string;
  color: string;
  perms: string;
};

export const MODULES: ModuleInfo[] = [
  { id: "scenes", name: "Usar cenas", desc: "Monta telas com câmera, letra e logo; troca sozinho conforme o que vai ao ar", icon: "camera", color: "#7c5cff", perms: "câmeras · saída" },
  { id: "import", name: "Importar apresentações", desc: "PowerPoint, Keynote, Impress e PDF viram slides (em Mídia › Apresentações)", icon: "file", color: "#ff8a65", perms: "arquivos" },
  { id: "interactive", name: "Interativos", desc: "Contagem regressiva, quiz com votação pelo celular e sorteios", icon: "clock", color: "#ffb547", perms: "saída · rede local" },
  { id: "remote", name: "Controle pelo celular", desc: "App Android e página web para passar slides e enviar mídia", icon: "monitor", color: "#3ddc97", perms: "rede local" },
];

const KEY = "lumen-modules-off";

/** Liga ou desliga "Usar cenas". Ao ligar, se nenhum telão segue as cenas, o principal passa a seguir,
 *  e o som do computador passa a sair pelo Lumen (pedido do usuário). Essa chave é à parte, na tela
 *  Som: desligar as cenas não mexe nela. */
export async function useScenes(on: boolean) {
  try {
    await screens.init();
    if (on && !screens.list.some((o) => o.role === "presentation" && o.scenes)) {
      await screens.save(screens.list.map((o) => (o.id === "main" ? { ...o, scenes: true } : o)));
    }
    await live.send({ type: "use_scenes", on });
    const g = live.general;
    if (on && g && !g.sound.computer && (await api.soundPrograms()).supported) {
      await live.patchGeneral({ sound: { ...g.sound, computer: true } });
      live.showInfo("O som do computador agora sai pelo Lumen. Para mudar, abra a tela Som.");
    }
  } catch (e) {
    live.showError(String(e));
  }
}

class Modules {
  off = $state<ModuleId[]>(JSON.parse(localStorage.getItem(KEY) ?? "[]"));
  on(id: ModuleId) {
    // "Usar cenas" vale também no telão e no celular: fica no núcleo.
    if (id === "scenes") return !!live.state?.scene_set.on;
    return !this.off.includes(id);
  }
  set(id: ModuleId, on: boolean) {
    if (id === "scenes") return void useScenes(on);
    this.off = on ? this.off.filter((x) => x !== id) : [...new Set([...this.off, id])];
    localStorage.setItem(KEY, JSON.stringify(this.off));
  }
}
export const modules = new Modules();
