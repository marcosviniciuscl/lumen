import { now as clockNow } from "./clock";
// Formatação de tempos dos retornos.

/** 32:15 ou 1:12:08. */
export function clockDur(ms: number): string {
  const t = Math.max(0, Math.floor(ms / 1000));
  const h = Math.floor(t / 3600);
  const m = Math.floor((t % 3600) / 60);
  const s = t % 60;
  const p = (n: number) => String(n).padStart(2, "0");
  return h ? `${h}:${p(m)}:${p(s)}` : `${p(m)}:${p(s)}`;
}

/** 10:47 */
export function hhmm(ms = clockNow()): string {
  return new Date(ms).toLocaleTimeString("pt-BR", { hour: "2-digit", minute: "2-digit" });
}

/** Relógio reativo que anda a cada `every` ms. */
export function ticker(every = 1000) {
  let now = $state(clockNow());
  $effect(() => {
    const t = setInterval(() => (now = clockNow()), every);
    return () => clearInterval(t);
  });
  return {
    get now() {
      return now;
    },
  };
}
