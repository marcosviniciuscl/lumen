// Módulos do Lumen (prancha 04): partes que a igreja pode ligar e desligar.
// Desligar só esconde do menu; nada é apagado.
export type ModuleId = "scenes" | "import" | "interactive" | "stream" | "remote";
export type ModuleInfo = {
  id: ModuleId;
  name: string;
  desc: string;
  icon: string;
  color: string;
  perms: string;
};

export const MODULES: ModuleInfo[] = [
  { id: "scenes", name: "Cenas e câmeras", desc: "Monta telas com câmera, letra e logo; troca sozinho conforme o que vai ao ar", icon: "camera", color: "#7c5cff", perms: "câmeras · saída" },
  { id: "stream", name: "Transmissão e OBS", desc: "Letra por cima da câmera no OBS, controle do OBS e transmissão direta", icon: "radio", color: "#ff5c5c", perms: "rede · saída" },
  { id: "import", name: "Importar apresentações", desc: "PowerPoint, Keynote, Impress e PDF viram slides (em Mídia › Apresentações)", icon: "file", color: "#ff8a65", perms: "arquivos" },
  { id: "interactive", name: "Interativos", desc: "Contagem regressiva, quiz com votação pelo celular e sorteios", icon: "clock", color: "#ffb547", perms: "saída · rede local" },
  { id: "remote", name: "Controle pelo celular", desc: "App Android e página web para passar slides e enviar mídia", icon: "monitor", color: "#3ddc97", perms: "rede local" },
];

const KEY = "lumen-modules-off";

class Modules {
  off = $state<ModuleId[]>(JSON.parse(localStorage.getItem(KEY) ?? "[]"));
  on(id: ModuleId) {
    return !this.off.includes(id);
  }
  set(id: ModuleId, on: boolean) {
    this.off = on ? this.off.filter((x) => x !== id) : [...new Set([...this.off, id])];
    localStorage.setItem(KEY, JSON.stringify(this.off));
  }
}
export const modules = new Modules();
