// O que foi ao ar, do mais novo ao mais antigo, e onde parou: a faixa
// "Continuar projeção" da tela Ao vivo volta a Bíblia no mesmo versículo, a
// música na mesma estrofe e o vídeo no mesmo ponto. Fica no navegador/
// programa (localStorage), não no núcleo.
import type { LiveState } from "./api";
import { now as clockNow } from "./clock";
import { playbackPosition } from "./media";

/**
 * `id`: item do culto, ou "interactive:countdown|quiz|raffle".
 * `slide`: slide em que parou (no quiz, a pergunta). `at`: última vez no ar;
 * `since`: quando entrou no ar desta vez. `pos`: onde o vídeo parou (ms).
 */
export type Entry = { id: string; slide: number; at: number; since: number; pos?: number };
const KEY = "lumen-recent";

function load(): Entry[] {
  try {
    const v = JSON.parse(localStorage.getItem(KEY) ?? "[]");
    if (!Array.isArray(v)) return [];
    return v
      .filter((e) => typeof e?.id === "string" && typeof e?.slide === "number")
      .map((e) => ({ id: e.id, slide: e.slide, at: Number(e.at) || 0, since: Number(e.since) || 0, pos: typeof e.pos === "number" ? e.pos : undefined }));
  } catch {
    return [];
  }
}

class Recent {
  list = $state<Entry[]>(load());

  private save() {
    localStorage.setItem(KEY, JSON.stringify(this.list));
  }

  /** O item foi ao ar (ou mudou de slide). */
  note(id: string | null | undefined, slide = 0, at = Date.now()) {
    if (!id) return;
    const first = this.list[0];
    if (first && first.id === id) {
      if (first.slide === slide) return;
      this.list = [{ ...first, slide, at }, ...this.list.slice(1)];
    } else {
      const old = this.list.find((e) => e.id === id);
      this.list = [{ id, slide, at, since: at, pos: old?.pos }, ...this.list.filter((e) => e.id !== id)].slice(0, 30);
    }
    this.save();
  }

  get(id: string) {
    return this.list.find((e) => e.id === id);
  }

  slideOf(id: string) {
    return this.get(id)?.slide ?? 0;
  }

  /** Anota o que mudou de um estado para o outro (a cada estado novo). */
  track(before: LiveState | null, s: LiveState) {
    const c = s.live;
    if (c && (c.item !== before?.live?.item || c.slide !== before?.live?.slide)) this.note(c.item, c.slide);

    const was = before?.live_media_item;
    if (was && was !== s.live_media_item && before?.live_media) {
      // Vídeo saiu do ar: guarda onde parou (terminou = volta ao começo).
      const m = before.live_media;
      const pos = m.kind === "video" ? playbackPosition(before.playback, clockNow()) : 0;
      const e = this.get(was);
      if (e) {
        e.pos = m.duration_ms > 0 && pos >= m.duration_ms - 1000 ? 0 : Math.round(pos);
        this.save();
      }
    }
    if (s.live_media_item && s.live_media_item !== was) this.note(s.live_media_item);

    const what = s.interactive.showing;
    const qi = s.interactive.quiz?.index ?? 0;
    if (what && (what !== before?.interactive.showing || (what === "quiz" && qi !== (before?.interactive.quiz?.index ?? 0))))
      this.note(`interactive:${what}`, what === "quiz" ? qi : 0);
  }
}

export const recent = new Recent();
