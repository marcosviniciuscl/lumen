// Interativos (contagem, quiz, sorteio): tipos iguais ao núcleo
// (crates/lumen-core/src/interactive.rs) e a mesma lógica para a demonstração.
export type Showing = "countdown" | "quiz" | "raffle";
export type Countdown = {
  ends_ms: number;
  title: string;
  subtitle: string;
  /** Duração total (barra e "Recomeçar"); 0 nas antigas. */
  total_ms?: number;
  /** Pausada: quanto faltava ao pausar. */
  paused_left_ms?: number | null;
};

/** Quanto falta na contagem (igual a `Countdown::left_ms` do núcleo). */
export const countdownLeft = (c: Countdown, now: number) => c.paused_left_ms ?? Math.max(0, c.ends_ms - now);
export type Question = { text: string; options: string[]; correct: number };
export type QuizDef = { title: string; questions: Question[]; seconds: number };
export type Vote = { option: number; at_ms: number };
export type Quiz = {
  def: QuizDef;
  index: number;
  started_ms: number;
  reveal: boolean;
  ranking: boolean;
  votes: Record<string, Vote>;
  names: Record<string, string>;
  scores: Record<string, number>;
};
export type Raffle = { pool: string[]; picked: string[]; at_ms: number };
export type Interactive = { showing: Showing | null; countdown: Countdown | null; quiz: Quiz | null; raffle: Raffle | null };

export type InteractiveCommand =
  | { type: "countdown_start"; seconds: number; title: string; subtitle?: string }
  | { type: "countdown_add"; seconds: number }
  | { type: "countdown_pause"; paused: boolean }
  | { type: "quiz_load"; quiz: QuizDef }
  | { type: "quiz_goto"; index: number }
  | { type: "quiz_next" }
  | { type: "quiz_reveal" }
  | { type: "quiz_ranking"; on: boolean }
  | { type: "quiz_vote"; voter: string; name: string; option: number }
  | { type: "raffle_pick"; pool?: string[]; remove?: boolean }
  | { type: "interactive_show"; what: Showing | null };

export const emptyInteractive = (): Interactive => ({ showing: null, countdown: null, quiz: null, raffle: null });

export function counts(q: Quiz): number[] {
  const c = Array(q.def.questions[q.index]?.options.length ?? 0).fill(0);
  for (const v of Object.values(q.votes)) if (v.option < c.length) c[v.option]++;
  return c;
}

export function ranking(q: Quiz): [string, number][] {
  return Object.entries(q.scores)
    .map(([id, p]) => [q.names[id] ?? "Sem nome", p] as [string, number])
    .sort((a, b) => b[1] - a[1] || a[0].localeCompare(b[0]));
}

export const fmtClock = (ms: number) => {
  const s = Math.max(0, Math.ceil(ms / 1000));
  const h = Math.floor(s / 3600), m = Math.floor((s % 3600) / 60), x = s % 60;
  const mm = String(m).padStart(2, "0"), ss = String(x).padStart(2, "0");
  return h ? `${h}:${mm}:${ss}` : `${mm}:${ss}`;
};

// ---------- Demonstração ----------
function score(q: Quiz) {
  const qq = q.def.questions[q.index];
  if (!qq) return;
  const limit = Math.max(1, q.def.seconds) * 1000;
  for (const [id, v] of Object.entries(q.votes)) {
    if (v.option !== qq.correct) continue;
    const took = Math.min(limit, Math.max(0, v.at_ms - q.started_ms));
    q.scores[id] = (q.scores[id] ?? 0) + 1000 - Math.floor((500 * took) / limit);
  }
}

/** Aplica um comando interativo. `false` se não for interativo. */
export function applyInteractive(it: Interactive, cmd: { type: string } & Record<string, any>, now = Date.now()): boolean {
  const c = cmd as InteractiveCommand;
  const quiz = () => {
    if (!it.quiz) throw new Error("nenhum quiz aberto");
    return it.quiz;
  };
  switch (c.type) {
    case "countdown_start": {
      const total = Math.min(86400, c.seconds) * 1000;
      it.countdown = { ends_ms: now + total, title: c.title.trim(), subtitle: (c.subtitle ?? "").trim(), total_ms: total };
      it.showing = "countdown";
      return true;
    }
    case "countdown_add": {
      const cd = it.countdown;
      if (!cd) throw new Error("nenhuma contagem aberta");
      const left = Math.min(86400000, Math.max(0, countdownLeft(cd, now) + c.seconds * 1000));
      if (cd.paused_left_ms != null) cd.paused_left_ms = left;
      else cd.ends_ms = now + left;
      cd.total_ms = Math.max(left, Math.max(0, (cd.total_ms ?? 0) + c.seconds * 1000));
      return true;
    }
    case "countdown_pause": {
      const cd = it.countdown;
      if (!cd) throw new Error("nenhuma contagem aberta");
      if (c.paused) cd.paused_left_ms ??= countdownLeft(cd, now);
      else if (cd.paused_left_ms != null) {
        cd.ends_ms = now + cd.paused_left_ms;
        cd.paused_left_ms = null;
      }
      return true;
    }
    case "quiz_load":
      if (!c.quiz.questions.length) throw new Error("o quiz precisa de pelo menos uma pergunta");
      for (const q of c.quiz.questions)
        if (q.options.length < 2 || q.options.length > 4 || q.correct >= q.options.length)
          throw new Error(`pergunta “${q.text}”: de 2 a 4 alternativas e uma certa`);
      it.quiz = { def: c.quiz, index: 0, started_ms: now, reveal: false, ranking: false, votes: {}, names: {}, scores: {} };
      return true;
    case "quiz_goto": {
      const q = quiz();
      if (c.index >= q.def.questions.length) throw new Error("pergunta não existe");
      if (!q.reveal) score(q);
      Object.assign(q, { index: c.index, started_ms: now, reveal: false, ranking: false, votes: {} });
      it.showing = "quiz";
      return true;
    }
    case "quiz_next": {
      const q = quiz();
      if (q.index + 1 >= q.def.questions.length) {
        if (!q.reveal) { score(q); q.reveal = true; }
        q.ranking = true;
        return true;
      }
      return applyInteractive(it, { type: "quiz_goto", index: q.index + 1 }, now);
    }
    case "quiz_reveal": {
      const q = quiz();
      if (!q.reveal) { score(q); q.reveal = true; }
      return true;
    }
    case "quiz_ranking": quiz().ranking = c.on; return true;
    case "quiz_vote": {
      const q = quiz();
      const n = q.def.questions[q.index]?.options.length ?? 0;
      if (q.reveal || now > q.started_ms + q.def.seconds * 1000 || c.option >= n) throw new Error("votação encerrada");
      q.names[c.voter] = c.name.trim() || "Sem nome";
      q.votes[c.voter] ??= { option: c.option, at_ms: now };
      return true;
    }
    case "raffle_pick": {
      const r = (it.raffle ??= { pool: [], picked: [], at_ms: 0 });
      const clean = (c.pool ?? []).map((s) => s.trim()).filter(Boolean);
      if (clean.length) { r.pool = clean; r.picked = []; }
      if (!r.pool.length) throw new Error("a lista do sorteio está vazia");
      const i = Math.floor(Math.random() * r.pool.length);
      r.picked.push(c.remove === false ? r.pool[i] : r.pool.splice(i, 1)[0]);
      r.at_ms = now;
      it.showing = "raffle";
      return true;
    }
    case "interactive_show":
      if (c.what && !it[c.what]) throw new Error("nada para mostrar");
      it.showing = c.what;
      return true;
  }
  return false;
}
