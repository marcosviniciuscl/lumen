// O que a tela Ao vivo mostra no centro: o que está por cima no telão agora
// (pilha dinâmica, stack.ts). A ordem das camadas em si não aparece para o
// operador: só o de cima ganha os controles.
import type { LiveState, OutputMode, ServiceItem } from "./api";
import type { Showing } from "./interactive";
import { playbackPosition } from "./media";
import { layers } from "./stack";

export type OnAir =
  /** Limpar, Fundo, Logo ou Preto: o que estava no ar fica guardado em `under`. */
  | { kind: "hidden"; mode: Exclude<OutputMode, "normal">; under: OnAir }
  | { kind: "interactive"; what: Showing }
  | { kind: "video"; item: ServiceItem | null }
  | { kind: "image"; item: ServiceItem | null }
  | { kind: "camera"; id: string }
  /** Bíblia, música, texto ou apresentação. */
  | { kind: "text"; item: ServiceItem }
  | { kind: "none" };

/** Vídeo que terminou e sumiu do telão (sem repetir e sem "Parar no fim"). */
export function videoEnded(s: LiveState, now: number, hold: boolean): boolean {
  const m = s.live_media;
  return !!m && m.kind === "video" && !m.looped && !hold && m.duration_ms > 0 && playbackPosition(s.playback, now) >= m.duration_ms;
}

function visible(s: LiveState, now: number, hold: boolean): OnAir {
  for (const l of [...layers(s.stack)].reverse()) {
    if (l === "interactive" && s.interactive.showing) return { kind: "interactive", what: s.interactive.showing };
    if (l === "text" && s.live) {
      const item = s.service.items.find((i) => i.id === s.live!.item);
      if (item) return { kind: "text", item };
    }
    if (l === "media") {
      if (s.live_camera) return { kind: "camera", id: s.live_camera };
      const m = s.live_media;
      // Fundo em loop (sem item do culto) fica atrás de tudo, como o papel de parede: não conta.
      if (m && m.kind !== "audio" && !(m.looped && !s.live_media_item) && !videoEnded(s, now, hold)) {
        const item = s.service.items.find((i) => i.id === s.live_media_item) ?? null;
        return { kind: m.kind === "video" ? "video" : "image", item };
      }
    }
  }
  return { kind: "none" };
}

export function onAir(s: LiveState, now: number, hold: boolean): OnAir {
  const under = visible(s, now, hold);
  if (s.mode === "black" || s.mode === "logo" || s.mode === "background") return { kind: "hidden", mode: s.mode, under };
  // Limpar só esconde o texto: vídeo, câmera e interativos continuam.
  if (s.mode === "clear" && under.kind === "text") return { kind: "hidden", mode: "clear", under };
  return under;
}

/** Chave do que está no ar, a mesma dos recentes (recent.svelte.ts). */
export function onAirKey(o: OnAir): string | null {
  switch (o.kind) {
    case "text": return o.item.id;
    case "video": case "image": return o.item?.id ?? null;
    case "interactive": return `interactive:${o.what}`;
    case "camera": return `camera:${o.id}`;
    case "hidden": return onAirKey(o.under);
    default: return null;
  }
}

/** "João 3" + "3:16" → "João 3:16". */
export function verseRef(item: ServiceItem, slide: number): string {
  const label = item.slides[slide]?.label;
  return label ? `${item.title.replace(/\s+\d+$/, "")} ${label}` : item.title;
}
