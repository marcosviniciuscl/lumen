// O botão Parar do controle pelo celular: espelho de `Stop.kt` (app Android).
import type { Command, LiveState } from "./api";
import { onAirName } from "./onair";
import { layers } from "./stack";

/** O que sai do ar: nome para mostrar e o comando. */
export type Stop = { name: string; cmd: Command };

const item = (s: LiveState, id: string | null | undefined) => s.service.items.find((i) => i.id === id) ?? null;

export function stopVerse(s: LiveState): Stop | null {
  const it = item(s, s.live?.item);
  return it?.kind === "bible" ? { name: onAirName(s, { kind: "text", item: it }), cmd: { type: "clear_text" } } : null;
}

/** Foto, vídeo ou música. Fundo em repetição com música: para a música. */
export function stopMedia(s: LiveState): Stop | null {
  const v = s.live_media, a = s.live_audio;
  if (v && !(v.looped && a)) return { name: v.name || (item(s, s.live_media_item)?.title ?? "mídia"), cmd: { type: "clear_media" } };
  if (a) return { name: a.name || (item(s, s.live_audio_item)?.title ?? "música"), cmd: { type: "stop_audio" } };
  return null;
}

/** O que está por cima no telão; sem nada nele, a música que toca. O de baixo volta. */
export function stopTop(s: LiveState): Stop | null {
  for (const l of [...layers(s.stack)].reverse()) {
    if (l === "interactive" && s.interactive.showing) {
      const name = { countdown: "contagem", quiz: "quiz", raffle: "sorteio" }[s.interactive.showing];
      return { name, cmd: { type: "interactive_show", what: null } };
    }
    const it = l === "text" ? item(s, s.live?.item) : null;
    if (it) return { name: onAirName(s, { kind: "text", item: it }), cmd: { type: "clear_text" } };
    if (l === "media") {
      const cam = s.live_camera;
      if (cam) return { name: s.cameras.find((c) => c.id === cam)?.name ?? "câmera", cmd: { type: "hide_camera" } };
      // O fundo em repetição só sai se for a única coisa no ar.
      if (s.live_media && (!s.live_media.looped || (!s.live && !s.live_audio))) return stopMedia(s);
    }
  }
  return stopMedia(s);
}
