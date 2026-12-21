// Hora "do Lumen". Vídeos e cronômetros guardam horários do computador do
// operador; uma tela pela rede (TV, celular) pode estar com o relógio
// adiantado ou atrasado, então ela soma a diferença medida pelo servidor.
let offset = 0;

/** Agora, na hora do computador do operador (ms). */
export const now = () => Date.now() + offset;

export function setClockOffset(ms: number) {
  offset = ms;
}
