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
export type QuizDef = {
  title: string;
  questions: Question[];
  seconds: number;
  /** Automático: mostra a resposta e passa para a próxima sozinho. */
  auto?: boolean;
  /** Segundos da contagem "Resposta em…" (padrão 3). */
  reveal_after?: number;
  /** Segundos com a resposta à mostra antes da próxima (padrão 8). */
  next_after?: number;
};
export type Vote = { option: number; at_ms: number };
/** Próximo passo do automático: `reveal` (vai mostrar a resposta) ou `next` (vai para a próxima). */
export type Step = { what: "reveal" | "next"; at_ms: number };
/** Entrou ou saiu da página do quiz (faixa da sala de espera). */
export type Presence = { name: string; joined: boolean; at_ms: number };
export type Quiz = {
  def: QuizDef;
  index: number;
  started_ms: number;
  reveal: boolean;
  ranking: boolean;
  votes: Record<string, Vote>;
  names: Record<string, string>;
  scores: Record<string, number>;
  /** Sala de espera: a primeira pergunta ainda não começou. */
  lobby?: boolean;
  /** Quem está com a página aberta: participante → nome. */
  online?: Record<string, string>;
  /** Últimos que entraram e saíram, o mais novo por último. */
  feed?: Presence[];
  step?: Step | null;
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
  | { type: "quiz_auto"; on: boolean }
  | { type: "quiz_presence"; online: Record<string, string> }
  | { type: "quiz_tick" }
  | { type: "raffle_pick"; pool?: string[]; remove?: boolean }
  | { type: "interactive_show"; what: Showing | null };

export const emptyInteractive = (): Interactive => ({ showing: null, countdown: null, quiz: null, raffle: null });

export function counts(q: Quiz): number[] {
  const c = Array(q.def.questions[q.index]?.options.length ?? 0).fill(0);
  for (const v of Object.values(q.votes)) if (v.option < c.length) c[v.option]++;
  return c;
}

/** [já responderam, conectados]: "Faltam 5 de 23" (igual a `Quiz::answered`). */
export function answered(q: Quiz): [number, number] {
  const ids = Object.keys(q.online ?? {});
  return [ids.filter((id) => q.votes[id]).length, ids.length];
}

/** Segundos que faltam para o próximo passo do automático (contagem no telão). */
export const stepLeft = (q: Quiz, now: number) => (q.step ? Math.max(0, Math.ceil((q.step.at_ms - now) / 1000)) : 0);

/** Nomes da sala de espera: quem entrou por último primeiro, depois os outros em ordem
 *  alfabética; no máximo `max` (igual a `lobby_names` do output.rs). Devolve [nomes, quantos sobraram]. */
export function lobbyNames(q: Quiz, max = LOBBY_MAX): [string[], number] {
  const left = Object.values(q.online ?? {});
  const out: string[] = [];
  const feed = q.feed ?? [];
  for (let i = feed.length - 1; i >= 0; i--) {
    if (!feed[i].joined) continue;
    const at = left.indexOf(feed[i].name);
    if (at >= 0) out.push(left.splice(at, 1)[0]);
  }
  left.sort((a, b) => (a.toLowerCase() < b.toLowerCase() ? -1 : a.toLowerCase() > b.toLowerCase() ? 1 : 0));
  out.push(...left);
  return [out.slice(0, max), Math.max(0, out.length - max)];
}
export const LOBBY_MAX = 12;

/** Texto do passo do automático no telão: "Resposta em 3", "Próxima pergunta em 8". */
export function stepLabel(q: Quiz, n: number): string {
  if (!q.step) return "";
  if (q.step.what === "reveal") return `Resposta em ${n}`;
  return q.index + 1 >= q.def.questions.length ? `Ranking final em ${n}` : `Próxima pergunta em ${n}`;
}

/** Tempo para responder (o mesmo padrão do `secs` do interactive.rs). */
export const DEFAULT_SECONDS = 40;
export const DEFAULT_REVEAL_AFTER = 3;
export const DEFAULT_NEXT_AFTER = 10;

/** O que o automático tem que fazer agora (igual a `Quiz::due`). */
function due(q: Quiz, now: number): Step | null {
  if (!q.def.auto || q.lobby || q.ranking) return null;
  if (q.step) return now >= q.step.at_ms ? q.step : null;
  if (q.reveal) return { what: "next", at_ms: now };
  const [done, total] = answered(q);
  return now >= q.started_ms + q.def.seconds * 1000 || (total > 0 && done === total) ? { what: "reveal", at_ms: now } : null;
}

/** O automático do quiz tem algo para fazer (a demonstração manda `quiz_tick`). */
export const quizDue = (it: Interactive, now: number) => it.showing === "quiz" && !!it.quiz && !!due(it.quiz, now);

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
      it.quiz = {
        def: {
          ...c.quiz,
          reveal_after: Math.min(60, c.quiz.reveal_after ?? DEFAULT_REVEAL_AFTER),
          next_after: Math.min(300, c.quiz.next_after ?? DEFAULT_NEXT_AFTER),
        },
        index: 0, started_ms: now, reveal: false, ranking: false, votes: {}, names: {}, scores: {},
        lobby: true, online: it.quiz?.online ?? {}, feed: [], step: null,
      };
      it.showing = "quiz";
      return true;
    case "quiz_goto": {
      const q = quiz();
      if (c.index >= q.def.questions.length) throw new Error("pergunta não existe");
      if (!q.reveal) score(q);
      Object.assign(q, { index: c.index, started_ms: now, reveal: false, ranking: false, lobby: false, step: null, votes: {} });
      it.showing = "quiz";
      return true;
    }
    case "quiz_next": {
      const q = quiz();
      const i = q.lobby ? 0 : q.index + 1;
      if (i >= q.def.questions.length) {
        if (!q.reveal) { score(q); q.reveal = true; }
        q.ranking = true;
        q.step = null;
        return true;
      }
      return applyInteractive(it, { type: "quiz_goto", index: i }, now);
    }
    case "quiz_reveal": {
      const q = quiz();
      if (q.lobby) throw new Error("o quiz ainda não começou");
      if (!q.reveal) { score(q); q.reveal = true; }
      q.step = null;
      return true;
    }
    case "quiz_ranking": { const q = quiz(); q.ranking = c.on; q.step = null; return true; }
    case "quiz_auto": { const q = quiz(); q.def.auto = c.on; q.step = null; return true; }
    case "quiz_presence": {
      const q = it.quiz;
      if (!q) return true;
      const before = q.online ?? {};
      const feed = q.feed ?? [];
      for (const [id, name] of Object.entries(c.online)) if (!(id in before)) feed.push({ name, joined: true, at_ms: now });
      for (const [id, name] of Object.entries(before)) if (!(id in c.online)) feed.push({ name, joined: false, at_ms: now });
      q.feed = feed.slice(-12);
      q.online = { ...c.online };
      return true;
    }
    case "quiz_tick": {
      const q = it.quiz;
      const step = q && due(q, now);
      if (!q || !step) return true;
      if (!q.step && step.what === "reveal") q.step = { what: "reveal", at_ms: now + (q.def.reveal_after ?? DEFAULT_REVEAL_AFTER) * 1000 };
      else if (q.step && step.what === "next") return applyInteractive(it, { type: "quiz_next" }, now);
      else {
        if (!q.reveal) { score(q); q.reveal = true; }
        q.step = { what: "next", at_ms: now + (q.def.next_after ?? DEFAULT_NEXT_AFTER) * 1000 };
      }
      return true;
    }
    case "quiz_vote": {
      const q = quiz();
      const n = q.def.questions[q.index]?.options.length ?? 0;
      if (q.lobby || q.reveal || now > q.started_ms + q.def.seconds * 1000 || c.option >= n) throw new Error("votação encerrada");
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

/** Sons do quiz no telão (espelho de `Cue` do interactive.rs; arquivos em assets/sons). */
export type Cue = "tick" | "tock" | "whoosh" | "ding" | "fanfare" | "pop";

/** Últimos segundos do tempo de resposta com tique-taque. */
export const TICK_LAST_SECS = 10;

/**
 * Diz que sons tocar a cada momento (espelho de `QuizCues` do interactive.rs: mudou um, mude o
 * outro). Chame a cada 100 ms enquanto o quiz está no ar. `visible`: o interativo aparece no
 * telão (logo, fundo e preto o cobrem).
 */
export class QuizCues {
  private seen = false;
  private question: number | null = null;
  private reveal = false;
  private ranking = false;
  private feedAt = 0;
  private beat: string | null = null;
  /** A próxima batida é o taque: o relógio sempre alterna; cada pergunta começa no tique. */
  private tock = false;

  update(it: Interactive, visible: boolean, now: number): Cue[] {
    const q = it.quiz;
    if (!q || it.showing !== "quiz" || !visible) {
      Object.assign(this, { seen: false, question: null, reveal: false, ranking: false, feedAt: 0, beat: null, tock: false });
      return [];
    }
    const question = !q.lobby && !q.ranking ? q.started_ms : null;
    const feed = q.feed ?? [];
    const feedAt = feed.length ? feed[feed.length - 1].at_ms : 0;
    let beat: [number, number, number] | null = null;
    if (q.step) {
      if (!q.lobby && !q.ranking) {
        const n = Math.ceil(Math.max(0, q.step.at_ms - now) / 1000);
        if (n >= 1) beat = [1, q.step.at_ms, n];
      }
    } else if (question !== null && !q.reveal) {
      const n = Math.ceil(Math.max(0, q.started_ms + q.def.seconds * 1000 - now) / 1000);
      if (n >= 1 && n <= TICK_LAST_SECS) beat = [0, q.started_ms, n];
    }
    const out: Cue[] = [];
    let tock = this.tock;
    if (this.seen) {
      if (question !== null && question !== this.question) {
        out.push("whoosh");
        tock = false;
      } else if (q.reveal && !this.reveal && question !== null) out.push("ding");
      if (q.ranking && !this.ranking && q.index + 1 >= q.def.questions.length) out.push("fanfare");
      if (q.lobby && feed.some((p) => p.joined && p.at_ms > this.feedAt)) out.push("pop");
      if (beat && beat.join() !== this.beat) {
        out.push(tock ? "tock" : "tick");
        tock = !tock;
      }
    }
    Object.assign(this, { seen: true, question, reveal: q.reveal, ranking: q.ranking, feedAt, beat: beat ? beat.join() : null, tock });
    return out;
  }
}
