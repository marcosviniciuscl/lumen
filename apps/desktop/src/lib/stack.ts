// Pilha dinâmica do telão: o que entrou no ar por último cobre o resto.
// Espelho de `LiveState::layers`/`raise`/`lower` (model.rs) e de
// `engine::restack` (engine.rs) do núcleo: mudou um, mude o outro.
import type { Command, Layer, LiveState } from "./api";

/** De baixo para cima: a ordem de antes da pilha dinâmica. */
export const DEFAULT_STACK: Layer[] = ["media", "text", "interactive"];

/** As três camadas de baixo para cima (lista estragada vira a padrão). */
export function layers(stack?: Layer[] | null): Layer[] {
  const ok = !!stack && stack.length === 3 && new Set(stack).size === 3 && stack.every((l) => DEFAULT_STACK.includes(l));
  return ok ? stack! : DEFAULT_STACK;
}

/** `a` está por cima de `b`? */
export function above(stack: Layer[] | null | undefined, a: Layer, b: Layer) {
  const l = layers(stack);
  return l.indexOf(a) > l.indexOf(b);
}

function raise(s: LiveState, l: Layer) {
  s.stack = [...layers(s.stack).filter((x) => x !== l), l];
}

function lower(s: LiveState, l: Layer) {
  s.stack = [l, ...layers(s.stack).filter((x) => x !== l)];
}

type Raise = "air" | "media" | "interactive";

/** O que o comando põe no ar. `air`: texto ou mídia, conforme o item. */
export function raiseOf(cmd: Command): Raise | null {
  const c = cmd as { type: string; preview?: boolean; audio?: boolean };
  switch (c.type) {
    case "go_live": case "preview_to_live": case "next": case "prev": return "air";
    case "show_bible": case "show_presentation": return c.preview ? null : "air";
    case "set_media_layer": case "show_remote": case "show_camera": return "media";
    case "media_play": return c.audio ? null : "media";
    case "countdown_start": case "quiz_load": case "quiz_goto": case "quiz_next": case "quiz_reveal":
    case "quiz_ranking": case "raffle_pick": case "interactive_show":
      return "interactive";
    // Votos do quiz chegam o tempo todo: não puxam o quiz para cima.
    default: return null;
  }
}

/** Igual ao `visual_air` do núcleo: foto/vídeo do culto indo ao ar sobe a mídia, não o texto que fica embaixo. */
export function visualAir(s: LiveState, cmd: Command, r: Raise | null): Raise | null {
  const c = cmd as { type: string; item?: string };
  const target = c.type === "go_live" ? c.item : c.type === "preview_to_live" ? s.preview?.item : undefined;
  const kind = target ? s.service.items.find((i) => i.id === target)?.kind : undefined;
  return r === "air" && (kind === "image" || kind === "video") ? "media" : r;
}

const same = (a: unknown, b: unknown) => JSON.stringify(a ?? null) === JSON.stringify(b ?? null);

/** Igual ao `restack` do núcleo. Fundo em loop vai para baixo de tudo. */
export function restack(before: LiveState, s: LiveState, r: Raise) {
  const media = () => {
    if (!s.live_camera && s.live_media?.looped) lower(s, "media");
    else raise(s, "media");
  };
  const visual = !!s.live_camera || (!!s.live_media && s.live_media.kind !== "audio");
  if (r === "air") {
    // Música (só som) não mexe no telão.
    if (same(s.live, before.live) && same(s.live_media, before.live_media) && !same(s.live_audio, before.live_audio)) return;
    if (s.live) raise(s, "text");
    else if (visual) media();
  } else if (r === "media") {
    if (visual) media();
  } else if (s.interactive.showing) {
    raise(s, "interactive");
  }
}
