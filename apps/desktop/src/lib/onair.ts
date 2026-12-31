// O que a tela Ao vivo mostra no centro: o que está por cima no telão agora
// (pilha dinâmica, stack.ts). A ordem das camadas em si não aparece para o
// operador: só o de cima ganha os controles.
import type { LiveState, OutputConfig, OutputMode, ServiceItem } from "./api";
import type { Showing } from "./interactive";
import { playbackPosition } from "./media";
import { busOf, type SceneDef } from "./scenes";
import { layers } from "./stack";

/** Telão que segue as cenas, com uma cena no ar que não mostra a projeção. */
export type SceneCover = { output: string; cfg: OutputConfig; scene: SceneDef };

export type OnAir =
  /** Limpar, Fundo, Logo ou Preto: o que estava no ar fica guardado em `under`. */
  | { kind: "hidden"; mode: Exclude<OutputMode, "normal">; under: OnAir }
  /** A cena no ar cobre a projeção (só câmera, logo…): o projetado fica guardado em `under`. */
  | ({ kind: "scene"; under: OnAir } & SceneCover)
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

export function onAir(s: LiveState, now: number, hold: boolean, cover: SceneCover | null = null): OnAir {
  const under = visible(s, now, hold);
  const shown: OnAir = cover ? { kind: "scene", ...cover, under } : under;
  // Fundo, logo e preto cobrem também as cenas.
  if (s.mode === "black" || s.mode === "logo" || s.mode === "background") return { kind: "hidden", mode: s.mode, under: shown };
  if (cover) return shown;
  // Limpar só esconde o texto: vídeo, câmera e interativos continuam.
  if (s.mode === "clear" && under.kind === "text") return { kind: "hidden", mode: "clear", under };
  return under;
}

/**
 * Telão aberto que segue as cenas e cuja cena no ar não mostra a projeção: o que foi projetado
 * não aparece lá. O centro do Ao vivo mostra a cena e o painel da direita avisa (mesma regra).
 */
export function sceneCover(s: LiveState, outputs: OutputConfig[], open: string[]): SceneCover | null {
  if (!s.scene_set.on) return null;
  for (const o of outputs) {
    if (o.role !== "presentation" || !o.scenes || o.network || !open.includes(o.id)) continue;
    const sc = s.scene_set.scenes.find((x) => x.id === busOf(s, o.id).program);
    if (!sc) continue;
    const shows = (t: string) => sc.layers.some((l) => l.visible && l.type === t);
    // Só texto no ar: a legenda também mostra.
    const ok = shows("projection") || (!s.live_media && !s.interactive.showing && shows("caption"));
    if (!ok) return { output: o.id, cfg: o, scene: sc };
  }
  return null;
}

/** A cena no ar do telão aberto que segue as cenas (o que ele mostra de verdade), se houver. */
export function sceneOutput(s: LiveState, outputs: OutputConfig[], open: string[]): SceneCover | null {
  if (!s.scene_set.on) return null;
  for (const o of outputs) {
    if (o.role !== "presentation" || !o.scenes || o.network || !open.includes(o.id)) continue;
    const sc = s.scene_set.scenes.find((x) => x.id === busOf(s, o.id).program);
    if (sc) return { output: o.id, cfg: o, scene: sc };
  }
  return null;
}

/** O telão aberto neste computador que a janela copia: o que segue as cenas, senão o primeiro. */
export function copiedScreen(s: LiveState, outputs: OutputConfig[], open: string[]): string | null {
  const here = outputs.find((o) => o.role === "presentation" && !o.network && open.includes(o.id));
  return sceneOutput(s, outputs, open)?.output ?? here?.id ?? null;
}

/** A cena que mostra a projeção inteira ("Só projeção"), para voltar a ela. */
export function projectionScene(s: LiveState): SceneDef | null {
  const sc = s.scene_set.scenes;
  const proj = (x: SceneDef, full: boolean) =>
    x.layers.some((l) => l.visible && l.type === "projection" && (!full || (l.w >= 99 && l.h >= 99)));
  return sc.find((x) => x.template === "projecao") ?? sc.find((x) => proj(x, true)) ?? sc.find((x) => proj(x, false)) ?? null;
}

/** Chave do que está no ar, a mesma dos recentes (recent.svelte.ts). */
export function onAirKey(o: OnAir): string | null {
  switch (o.kind) {
    case "text": return o.item.id;
    case "video": case "image": return o.item?.id ?? null;
    case "interactive": return `interactive:${o.what}`;
    case "camera": return `camera:${o.id}`;
    case "hidden": case "scene": return onAirKey(o.under);
    default: return null;
  }
}

/** Nome curto do que está no ar ("João 3:16", "o quiz"), para "Voltar para…" e o controle rápido. */
export function onAirName(s: LiveState, x: OnAir): string {
  switch (x.kind) {
    case "text": return x.item.kind === "bible" && s.live ? verseRef(x.item, s.live.slide) : x.item.title;
    case "video": case "image": return x.item?.title ?? s.live_media?.name ?? "";
    case "camera": return s.cameras.find((c) => c.id === x.id)?.name ?? "Câmera";
    case "interactive": return x.what === "countdown" ? "a contagem" : x.what === "quiz" ? "o quiz" : "o sorteio";
    case "scene": return `a cena ${x.scene.name}`;
    default: return "";
  }
}

/** "João 3" + "3:16" → "João 3:16". */
export function verseRef(item: ServiceItem, slide: number): string {
  const label = item.slides[slide]?.label;
  return label ? `${item.title.replace(/\s+\d+$/, "")} ${label}` : item.title;
}
