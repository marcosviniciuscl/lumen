// "Continuar projeção" (tela Ao vivo, pranchas 16a a 16d): o que já foi ao ar,
// com onde parou e como voltar lá.
import type { LiveState } from "../../api";
import { countdownLeft, fmtClock } from "../../interactive";
import { INTERACTIVE_COLOR, KIND_COLOR, KIND_LABEL } from "../../kinds";
import { live } from "../../live.svelte";
import { fmtTime } from "../../media";
import { recent } from "../../recent.svelte";

export type RecentItem = {
  key: string;
  title: string;
  /** "Bíblia", "Música", "Interativo"… */
  label: string;
  color: string;
  /** "parou em 3:16". */
  stopped: string;
  /** Hora em que esteve no ar ("9:58"). */
  time: string;
  resume: () => Promise<void>;
};

const hm = (ms: number) => {
  if (!ms) return "";
  const d = new Date(ms);
  return `${d.getHours()}:${String(d.getMinutes()).padStart(2, "0")}`;
};

export function recentItems(s: LiveState, exclude: string | null, max = 8, now = Date.now()): RecentItem[] {
  const out: RecentItem[] = [];
  for (const e of recent.list) {
    if (out.length >= max) break;
    if (e.id === exclude) continue;
    const time = hm(e.at);
    if (e.id.startsWith("interactive:")) {
      const it = s.interactive;
      const what = e.id.slice(12);
      const base = { key: e.id, label: "Interativo", color: INTERACTIVE_COLOR, time };
      const show = () => live.send({ type: "interactive_show", what: what as "countdown" });
      if (what === "countdown" && it.countdown) {
        const left = countdownLeft(it.countdown, now);
        out.push({ ...base, title: it.countdown.title || "Contagem regressiva", stopped: left > 0 ? `faltam ${fmtClock(left)}` : "terminou", resume: show });
      } else if (what === "quiz" && it.quiz) {
        out.push({ ...base, title: it.quiz.def.title || "Quiz bíblico", stopped: `pergunta ${it.quiz.index + 1} de ${it.quiz.def.questions.length}`, resume: show });
      } else if (what === "raffle" && it.raffle) {
        const n = it.raffle.picked.length;
        out.push({ ...base, title: "Sorteio", stopped: n ? `${n} ${n === 1 ? "sorteado" : "sorteados"}` : "", resume: show });
      }
      continue;
    }
    const item = s.service.items.find((i) => i.id === e.id);
    if (!item || item.kind === "audio") continue;
    const i = Math.min(e.slide, Math.max(0, item.slides.length - 1));
    const n = item.slides.length;
    let stopped = "";
    if (item.kind === "bible" || (item.kind === "song" && n > 1)) stopped = item.slides[i]?.label ? `parou em ${item.slides[i].label}` : "";
    else if (item.kind === "text" && n > 1) stopped = `parou em ${i + 1} de ${n}`;
    else if (item.kind === "presentation" && n > 1) stopped = `parou na página ${i + 1}`;
    else if (item.kind === "video" && e.pos) stopped = `parou em ${fmtTime(e.pos)}`;
    out.push({
      key: e.id,
      title: item.title,
      label: KIND_LABEL[item.kind],
      color: KIND_COLOR[item.kind],
      stopped,
      time,
      resume: async () => {
        await live.send({ type: "go_live", item: item.id, slide: i });
        // Vídeo continua de onde parou.
        if (item.kind === "video" && e.pos) await live.send({ type: "media_seek", ms: e.pos });
      },
    });
  }
  return out;
}
