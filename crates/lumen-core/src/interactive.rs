//! Interativos (prancha 10): contagem regressiva antes do culto, quiz bíblico
//! com votação pelo celular (página no navegador, sem app) e sorteio.
//!
//! O que estiver em `showing` toma conta do telão por cima da projeção, até
//! o operador fechar.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Showing {
    Countdown,
    Quiz,
    Raffle,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Countdown {
    /// Quando termina (ms desde 1970, relógio do computador).
    pub ends_ms: u64,
    /// "O culto começa em".
    pub title: String,
    /// Linha de baixo: "Hoje 19h · Culto de jovens".
    #[serde(default)]
    pub subtitle: String,
    /// Duração total (barra de progresso e "Recomeçar" da tela Ao vivo). 0 nas antigas.
    #[serde(default)]
    pub total_ms: u64,
    /// Pausada: quanto faltava ao pausar (o telão mostra parado). `None` = correndo.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub paused_left_ms: Option<u64>,
}

impl Countdown {
    /// Quanto falta agora.
    pub fn left_ms(&self, now: u64) -> u64 {
        self.paused_left_ms.unwrap_or_else(|| self.ends_ms.saturating_sub(now))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Question {
    pub text: String,
    /// Até 4 alternativas (A, B, C, D).
    pub options: Vec<String>,
    /// Índice da alternativa certa.
    pub correct: u8,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuizDef {
    pub title: String,
    pub questions: Vec<Question>,
    /// Segundos para responder cada pergunta.
    #[serde(default = "secs")]
    pub seconds: u32,
    /// Automático: quando todos responderem ou o tempo acabar, mostra a resposta e passa para a
    /// próxima sozinho (`QuizAuto` troca no meio do quiz). Desligado: o operador aperta.
    #[serde(default)]
    pub auto: bool,
    /// Automático: segundos da contagem "Resposta em…" antes de mostrar a resposta.
    #[serde(default = "reveal_secs")]
    pub reveal_after: u32,
    /// Automático: segundos com a resposta à mostra antes da próxima pergunta.
    #[serde(default = "next_secs")]
    pub next_after: u32,
}

fn secs() -> u32 {
    40
}

fn reveal_secs() -> u32 {
    3
}

fn next_secs() -> u32 {
    10
}

/// Próximo passo do automático do quiz.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StepKind {
    /// Vai mostrar a resposta.
    Reveal,
    /// Vai para a próxima pergunta (ou o ranking final).
    Next,
}

/// O automático vai fazer `what` em `at_ms` (o telão e o celular mostram a contagem).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Step {
    pub what: StepKind,
    pub at_ms: u64,
}

/// Alguém entrou ou saiu da página do quiz (a faixa da sala de espera).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Presence {
    pub name: String,
    pub joined: bool,
    pub at_ms: u64,
}

/// Quantos entraram e saíram ficam na faixa.
const FEED_MAX: usize = 12;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Vote {
    pub option: u8,
    pub at_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Quiz {
    pub def: QuizDef,
    pub index: usize,
    /// Quando a pergunta atual começou (vale para o tempo e os pontos).
    pub started_ms: u64,
    /// Resposta certa à mostra.
    pub reveal: bool,
    /// Ranking no telão em vez da pergunta.
    pub ranking: bool,
    /// Votos da pergunta atual: participante → voto.
    pub votes: BTreeMap<String, Vote>,
    /// Nome de cada participante.
    pub names: BTreeMap<String, String>,
    /// Pontos de cada participante.
    pub scores: BTreeMap<String, u32>,
    /// Sala de espera: o quiz abriu e a primeira pergunta ainda não começou.
    #[serde(default)]
    pub lobby: bool,
    /// Quem está com a página do quiz aberta agora: participante → nome (o servidor avisa).
    #[serde(default)]
    pub online: BTreeMap<String, String>,
    /// Últimos que entraram e saíram, o mais novo por último.
    #[serde(default)]
    pub feed: Vec<Presence>,
    /// Próximo passo do automático.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub step: Option<Step>,
}

impl Quiz {
    /// (Já responderam, conectados): "Faltam 5 de 23". Só conta quem está conectado.
    pub fn answered(&self) -> (usize, usize) {
        let done = self.online.keys().filter(|id| self.votes.contains_key(*id)).count();
        (done, self.online.len())
    }

    fn ends_ms(&self) -> u64 {
        self.started_ms + u64::from(self.def.seconds) * 1000
    }

    /// O que o automático tem que fazer agora, se tiver.
    fn due(&self, now: u64) -> Option<Step> {
        if !self.def.auto || self.lobby || self.ranking {
            return None;
        }
        match self.step {
            Some(s) => (now >= s.at_ms).then_some(s),
            None if self.reveal => Some(Step { what: StepKind::Next, at_ms: now }),
            None => {
                let (done, total) = self.answered();
                (now >= self.ends_ms() || (total > 0 && done == total)).then_some(Step { what: StepKind::Reveal, at_ms: now })
            }
        }
    }

    pub fn question(&self) -> Option<&Question> {
        self.def.questions.get(self.index)
    }

    /// Votos por alternativa.
    pub fn counts(&self) -> Vec<u32> {
        let n = self.question().map(|q| q.options.len()).unwrap_or(0);
        let mut c = vec![0; n];
        for v in self.votes.values() {
            if let Some(x) = c.get_mut(v.option as usize) {
                *x += 1;
            }
        }
        c
    }

    /// Ranking: (nome, pontos), do maior para o menor.
    pub fn ranking(&self) -> Vec<(String, u32)> {
        let mut r: Vec<_> = self
            .scores
            .iter()
            .map(|(id, p)| (self.names.get(id).cloned().unwrap_or_else(|| "Sem nome".into()), *p))
            .collect();
        r.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        r
    }

    /// Dá os pontos da pergunta atual (só uma vez): certo vale 500 a 1000,
    /// mais para quem respondeu mais rápido.
    fn score(&mut self) {
        let Some(q) = self.question() else { return };
        let correct = q.correct;
        let limit = u64::from(self.def.seconds.max(1)) * 1000;
        for (id, v) in &self.votes {
            if v.option == correct {
                let took = v.at_ms.saturating_sub(self.started_ms).min(limit);
                let pts = 1000 - (500 * took / limit) as u32;
                *self.scores.entry(id.clone()).or_default() += pts;
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Raffle {
    /// Quem ainda está concorrendo.
    pub pool: Vec<String>,
    /// Sorteados, o último é o mais novo.
    pub picked: Vec<String>,
    /// Quando foi o último sorteio (o telão anima a roleta).
    pub at_ms: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Interactive {
    pub showing: Option<Showing>,
    pub countdown: Option<Countdown>,
    pub quiz: Option<Quiz>,
    pub raffle: Option<Raffle>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum InteractiveCommand {
    /// Começa (ou muda) a contagem e mostra no telão.
    CountdownStart {
        seconds: u32,
        title: String,
        #[serde(default)]
        subtitle: String,
    },
    /// Soma (ou tira, se negativo) segundos da contagem: ±1 min na tela Ao vivo.
    CountdownAdd { seconds: i32 },
    /// Pausa ou continua a contagem.
    CountdownPause { paused: bool },
    QuizLoad { quiz: QuizDef },
    QuizGoto { index: usize },
    QuizNext,
    QuizReveal,
    QuizRanking { on: bool },
    /// Voto de um celular (chega pela página do quiz).
    QuizVote { voter: String, name: String, option: u8 },
    /// Liga ou desliga o automático no meio do quiz.
    QuizAuto { on: bool },
    /// Quem está com a página aberta (o servidor manda quando muda): participante → nome.
    QuizPresence { online: BTreeMap<String, String> },
    /// Relógio do automático (o motor chama quando `quiz_due`).
    QuizTick,
    /// Sorteia um nome. `pool` vazio usa a lista atual.
    RafflePick {
        #[serde(default)]
        pool: Vec<String>,
        /// Tira o sorteado da lista.
        #[serde(default = "yes")]
        remove: bool,
    },
    /// Mostra no telão (ou `None` para voltar à projeção).
    InteractiveShow { what: Option<Showing> },
}

fn yes() -> bool {
    true
}

/// Número quase aleatório sem depender de crate de sorteio.
fn random(n: usize) -> usize {
    let b = uuid::Uuid::new_v4();
    let x = u64::from_le_bytes(b.as_bytes()[..8].try_into().unwrap());
    (x % n as u64) as usize
}

impl Interactive {
    /// A contagem está no telão e zerou há `after_ms` ou mais (pausada nunca acaba).
    pub fn countdown_expired(&self, now: u64, after_ms: u64) -> bool {
        self.showing == Some(Showing::Countdown)
            && self.countdown.as_ref().is_some_and(|c| c.paused_left_ms.is_none() && now >= c.ends_ms.saturating_add(after_ms))
    }

    /// O automático do quiz tem algo para fazer agora (o motor manda `QuizTick`).
    pub fn quiz_due(&self, now: u64) -> bool {
        self.showing == Some(Showing::Quiz) && self.quiz.as_ref().is_some_and(|q| q.due(now).is_some())
    }

    pub fn apply(&mut self, cmd: InteractiveCommand, now: u64) -> Result<(), String> {
        use InteractiveCommand::*;
        match cmd {
            CountdownStart { seconds, title, subtitle } => {
                let total_ms = u64::from(seconds.min(24 * 3600)) * 1000;
                self.countdown = Some(Countdown {
                    ends_ms: now + total_ms,
                    title: title.trim().chars().take(80).collect(),
                    subtitle: subtitle.trim().chars().take(80).collect(),
                    total_ms,
                    paused_left_ms: None,
                });
                self.showing = Some(Showing::Countdown);
            }
            CountdownAdd { seconds } => {
                let c = self.countdown.as_mut().ok_or("nenhuma contagem aberta")?;
                let delta = i64::from(seconds) * 1000;
                let left = (c.left_ms(now) as i64 + delta).clamp(0, 24 * 3600 * 1000) as u64;
                match c.paused_left_ms.as_mut() {
                    Some(p) => *p = left,
                    None => c.ends_ms = now + left,
                }
                c.total_ms = ((c.total_ms as i64 + delta).max(0) as u64).max(left);
            }
            CountdownPause { paused } => {
                let c = self.countdown.as_mut().ok_or("nenhuma contagem aberta")?;
                if paused {
                    if c.paused_left_ms.is_none() {
                        c.paused_left_ms = Some(c.left_ms(now));
                    }
                } else if let Some(left) = c.paused_left_ms.take() {
                    c.ends_ms = now + left;
                }
            }
            QuizLoad { mut quiz } => {
                quiz.reveal_after = quiz.reveal_after.min(60);
                quiz.next_after = quiz.next_after.min(300);
                if quiz.questions.is_empty() {
                    return Err("o quiz precisa de pelo menos uma pergunta".into());
                }
                for q in &quiz.questions {
                    if q.options.len() < 2 || q.options.len() > 4 || q.correct as usize >= q.options.len() {
                        return Err(format!("pergunta “{}”: de 2 a 4 alternativas e uma certa", q.text));
                    }
                }
                // Quem já está com a página aberta continua na sala do quiz novo.
                let online = self.quiz.take().map(|q| q.online).unwrap_or_default();
                self.quiz = Some(Quiz {
                    def: quiz,
                    index: 0,
                    started_ms: now,
                    reveal: false,
                    ranking: false,
                    votes: Default::default(),
                    names: Default::default(),
                    scores: Default::default(),
                    lobby: true,
                    online,
                    feed: Vec::new(),
                    step: None,
                });
                // Abre a sala de espera no telão (QR, quem entrou); "Começar perguntas" segue.
                self.showing = Some(Showing::Quiz);
            }
            QuizGoto { index } => {
                let q = self.quiz.as_mut().ok_or("nenhum quiz aberto")?;
                if index >= q.def.questions.len() {
                    return Err("pergunta não existe".into());
                }
                if !q.reveal {
                    q.score();
                }
                q.index = index;
                q.started_ms = now;
                q.reveal = false;
                q.ranking = false;
                q.lobby = false;
                q.step = None;
                q.votes.clear();
                self.showing = Some(Showing::Quiz);
            }
            QuizNext => {
                let q = self.quiz.as_ref().ok_or("nenhum quiz aberto")?;
                // Da sala de espera vai para a primeira.
                let i = if q.lobby { 0 } else { q.index + 1 };
                let total = self.quiz.as_ref().map(|q| q.def.questions.len()).unwrap_or(0);
                if i >= total {
                    // Acabaram as perguntas: mostra o ranking final.
                    let q = self.quiz.as_mut().unwrap();
                    if !q.reveal {
                        q.score();
                        q.reveal = true;
                    }
                    q.ranking = true;
                    q.step = None;
                } else {
                    return self.apply(QuizGoto { index: i }, now);
                }
            }
            QuizReveal => {
                let q = self.quiz.as_mut().ok_or("nenhum quiz aberto")?;
                if q.lobby {
                    return Err("o quiz ainda não começou".into());
                }
                if !q.reveal {
                    q.score();
                    q.reveal = true;
                }
                // O automático segue a partir daqui ("Próxima pergunta em…").
                q.step = None;
            }
            QuizRanking { on } => {
                let q = self.quiz.as_mut().ok_or("nenhum quiz aberto")?;
                q.ranking = on;
                q.step = None;
            }
            QuizAuto { on } => {
                let q = self.quiz.as_mut().ok_or("nenhum quiz aberto")?;
                q.def.auto = on;
                q.step = None;
            }
            QuizPresence { online } => {
                // Sem quiz aberto não há sala: nada a fazer (o servidor manda de novo quando abrir).
                let Some(q) = self.quiz.as_mut() else { return Ok(()) };
                for (id, name) in &online {
                    if !q.online.contains_key(id) {
                        q.feed.push(Presence { name: name.clone(), joined: true, at_ms: now });
                    }
                }
                for (id, name) in &q.online {
                    if !online.contains_key(id) {
                        q.feed.push(Presence { name: name.clone(), joined: false, at_ms: now });
                    }
                }
                let extra = q.feed.len().saturating_sub(FEED_MAX);
                q.feed.drain(..extra);
                q.online = online;
            }
            QuizTick => {
                let Some(step) = self.quiz.as_ref().and_then(|q| q.due(now)) else { return Ok(()) };
                let q = self.quiz.as_mut().unwrap();
                match (q.step, step.what) {
                    // Todos responderam ou acabou o tempo: começa a contagem para a resposta.
                    (None, StepKind::Reveal) => {
                        q.step = Some(Step { what: StepKind::Reveal, at_ms: now + u64::from(q.def.reveal_after) * 1000 });
                    }
                    // A resposta já está à mostra (contagem acabou ou o operador mostrou).
                    (Some(_), StepKind::Reveal) | (None, StepKind::Next) => {
                        if !q.reveal {
                            q.score();
                            q.reveal = true;
                        }
                        q.step = Some(Step { what: StepKind::Next, at_ms: now + u64::from(q.def.next_after) * 1000 });
                    }
                    (Some(_), StepKind::Next) => return self.apply(QuizNext, now),
                }
            }
            QuizVote { voter, name, option } => {
                let q = self.quiz.as_mut().ok_or("nenhum quiz aberto")?;
                let n = q.question().map(|x| x.options.len()).unwrap_or(0);
                let late = now > q.ends_ms();
                if q.lobby || q.reveal || late || option as usize >= n || voter.is_empty() {
                    return Err("votação encerrada para esta pergunta".into());
                }
                let name: String = name.trim().chars().take(30).collect();
                q.names.insert(voter.clone(), if name.is_empty() { "Sem nome".into() } else { name });
                // Vale o primeiro voto.
                q.votes.entry(voter).or_insert(Vote { option, at_ms: now });
            }
            RafflePick { pool, remove } => {
                let r = self.raffle.get_or_insert(Raffle { pool: vec![], picked: vec![], at_ms: 0 });
                let clean: Vec<String> = pool.iter().map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
                if !clean.is_empty() {
                    r.pool = clean;
                    r.picked.clear();
                }
                if r.pool.is_empty() {
                    return Err("a lista do sorteio está vazia".into());
                }
                let i = random(r.pool.len());
                let who = if remove { r.pool.remove(i) } else { r.pool[i].clone() };
                r.picked.push(who);
                r.at_ms = now;
                self.showing = Some(Showing::Raffle);
            }
            InteractiveShow { what } => {
                let ok = match what {
                    Some(Showing::Countdown) => self.countdown.is_some(),
                    Some(Showing::Quiz) => self.quiz.is_some(),
                    Some(Showing::Raffle) => self.raffle.is_some(),
                    None => true,
                };
                if !ok {
                    return Err("nada para mostrar".into());
                }
                self.showing = what;
            }
        }
        Ok(())
    }
}

/// Sons do quiz no telão. Quem toca é o `src-tauri/src/sound.rs` (no aparelho de som escolhido);
/// sem libmpv, a interface. Os arquivos ficam em `apps/desktop/src/lib/assets/sons/`
/// (`scripts/sons-quiz.py`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Cue {
    /// Relógio, uma batida por segundo (alterna com `Tock`): contagens do automático e os
    /// últimos segundos do tempo de resposta.
    Tick,
    Tock,
    /// Entrou a próxima pergunta.
    Whoosh,
    /// A resposta certa apareceu.
    Ding,
    /// Ranking final.
    Fanfare,
    /// Alguém entrou na sala de espera.
    Pop,
}

/// Últimos segundos do tempo de resposta com tique-taque.
pub const TICK_LAST_SECS: u64 = 10;

/// Acompanha o quiz no telão e diz que sons tocar. Chame a cada estado e de 100 em 100 ms
/// enquanto o quiz está no ar. Espelho em TypeScript: `QuizCues` em `interactive.ts`.
#[derive(Debug, Default, Clone)]
pub struct QuizCues {
    /// Já viu o quiz no telão: a primeira olhada só anota (nada do que já estava toca).
    seen: bool,
    /// Pergunta à mostra (`started_ms`); `None` na sala de espera e no ranking.
    question: Option<u64>,
    reveal: bool,
    ranking: bool,
    /// Hora do último que entrou ou saiu já visto.
    feed_at: u64,
    /// Última batida do relógio: (contagem do automático = 1 ou tempo de resposta = 0, a que
    /// contagem pertence, o número).
    beat: Option<(u8, u64, u64)>,
    /// A próxima batida é o taque: o relógio sempre alterna (o voto que chega no meio da
    /// contagem não dá dois tiques seguidos). Cada pergunta começa no tique.
    tock: bool,
}

impl QuizCues {
    /// `visible`: o interativo aparece no telão (não está escondido por logo, fundo ou preto).
    pub fn update(&mut self, it: &Interactive, visible: bool, now: u64) -> Vec<Cue> {
        let q = match (&it.quiz, it.showing, visible) {
            (Some(q), Some(Showing::Quiz), true) => q,
            _ => {
                *self = Self::default();
                return Vec::new();
            }
        };
        let question = (!q.lobby && !q.ranking).then_some(q.started_ms);
        let feed_at = q.feed.last().map_or(0, |p| p.at_ms);
        let beat = match q.step {
            Some(s) if !q.lobby && !q.ranking => {
                let n = s.at_ms.saturating_sub(now).div_ceil(1000);
                (n >= 1).then_some((1, s.at_ms, n))
            }
            None if question.is_some() && !q.reveal => {
                let n = q.ends_ms().saturating_sub(now).div_ceil(1000);
                (1..=TICK_LAST_SECS).contains(&n).then_some((0, q.started_ms, n))
            }
            _ => None,
        };
        let mut out = Vec::new();
        let mut tock = self.tock;
        if self.seen {
            if question.is_some() && question != self.question {
                out.push(Cue::Whoosh);
                tock = false;
            } else if q.reveal && !self.reveal && question.is_some() {
                out.push(Cue::Ding);
            }
            if q.ranking && !self.ranking && q.index + 1 >= q.def.questions.len() {
                out.push(Cue::Fanfare);
            }
            if q.lobby && q.feed.iter().any(|p| p.joined && p.at_ms > self.feed_at) {
                out.push(Cue::Pop);
            }
            if beat.is_some() && beat != self.beat {
                out.push(if tock { Cue::Tock } else { Cue::Tick });
                tock = !tock;
            }
        }
        *self = Self { seen: true, question, reveal: q.reveal, ranking: q.ranking, feed_at, beat, tock };
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn quiz() -> QuizDef {
        QuizDef {
            title: "Heróis da fé".into(),
            seconds: 20,
            auto: false,
            reveal_after: 3,
            next_after: 8,
            questions: vec![
                Question { text: "Cova dos leões?".into(), options: vec!["José".into(), "Daniel".into()], correct: 1 },
                Question { text: "Arca?".into(), options: vec!["Noé".into(), "Moisés".into()], correct: 0 },
            ],
        }
    }

    #[test]
    fn quiz_votes_scores_and_ranking() {
        let mut it = Interactive::default();
        it.apply(InteractiveCommand::QuizLoad { quiz: quiz() }, 0).unwrap();
        it.apply(InteractiveCommand::QuizGoto { index: 0 }, 1000).unwrap();
        assert_eq!(it.showing, Some(Showing::Quiz));
        let vote = |it: &mut Interactive, v: &str, o: u8, t: u64| {
            it.apply(InteractiveCommand::QuizVote { voter: v.into(), name: v.to_uppercase(), option: o }, t)
        };
        vote(&mut it, "ana", 1, 1000).unwrap(); // na hora: 1000 pontos
        vote(&mut it, "bia", 1, 11000).unwrap(); // na metade: 750
        vote(&mut it, "caio", 0, 2000).unwrap(); // errou
        vote(&mut it, "ana", 0, 3000).unwrap(); // segundo voto não conta
        assert_eq!(it.quiz.as_ref().unwrap().counts(), vec![1, 2]);
        assert!(vote(&mut it, "dan", 1, 30000).is_err(), "depois do tempo não vale");
        it.apply(InteractiveCommand::QuizReveal, 12000).unwrap();
        it.apply(InteractiveCommand::QuizReveal, 12000).unwrap(); // não pontua duas vezes
        let q = it.quiz.as_ref().unwrap();
        assert_eq!(q.ranking(), vec![("ANA".to_string(), 1000), ("BIA".to_string(), 750)]);
        it.apply(InteractiveCommand::QuizNext, 13000).unwrap();
        assert_eq!(it.quiz.as_ref().unwrap().index, 1);
        it.apply(InteractiveCommand::QuizNext, 14000).unwrap();
        assert!(it.quiz.as_ref().unwrap().ranking, "acabou: ranking final");
        let bad = QuizDef { questions: vec![Question { text: "x".into(), options: vec!["a".into()], correct: 0 }], ..quiz() };
        assert!(it.apply(InteractiveCommand::QuizLoad { quiz: bad }, 0).is_err());
    }

    #[test]
    fn quiz_lobby_presence_and_auto() {
        use InteractiveCommand as C;
        let mut it = Interactive::default();
        let online = |pairs: &[(&str, &str)]| C::QuizPresence {
            online: pairs.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect(),
        };
        // Sem quiz aberto, a presença não faz nada (e não dá erro).
        it.apply(online(&[("ana", "Ana")]), 0).unwrap();
        it.apply(C::QuizLoad { quiz: QuizDef { auto: true, ..quiz() } }, 0).unwrap();
        let q = |it: &Interactive| it.quiz.clone().unwrap();
        assert!(q(&it).lobby, "abre na sala de espera");
        assert_eq!(it.showing, Some(Showing::Quiz));
        assert!(it.apply(C::QuizVote { voter: "ana".into(), name: "Ana".into(), option: 1 }, 10).is_err(), "na sala não vota");
        assert!(it.apply(C::QuizReveal, 10).is_err());

        // Entrou, entrou, saiu: a faixa guarda na ordem.
        it.apply(online(&[("ana", "Ana"), ("bia", "Bia")]), 100).unwrap();
        it.apply(online(&[("bia", "Bia"), ("caio", "Caio")]), 200).unwrap();
        let feed: Vec<_> = q(&it).feed.iter().map(|p| (p.name.clone(), p.joined)).collect();
        assert_eq!(feed, vec![("Ana".into(), true), ("Bia".into(), true), ("Caio".into(), true), ("Ana".into(), false)]);
        assert!(!it.quiz_due(1_000_000), "na sala o automático espera o operador");

        // "Começar perguntas": da sala vai para a primeira.
        it.apply(C::QuizNext, 1000).unwrap();
        assert_eq!((q(&it).lobby, q(&it).index), (false, 0));
        assert_eq!(q(&it).answered(), (0, 2));
        it.apply(C::QuizVote { voter: "bia".into(), name: "Bia".into(), option: 1 }, 2000).unwrap();
        it.apply(C::QuizVote { voter: "dan".into(), name: "Dan".into(), option: 1 }, 2000).unwrap();
        assert_eq!(q(&it).answered(), (1, 2), "quem não está conectado não conta");
        assert!(!it.quiz_due(3000));
        it.apply(C::QuizVote { voter: "caio".into(), name: "Caio".into(), option: 0 }, 3000).unwrap();

        // Todos responderam: contagem de 3 s, resposta, 8 s, próxima.
        assert!(it.quiz_due(3100));
        it.apply(C::QuizTick, 3100).unwrap();
        assert_eq!(q(&it).step, Some(Step { what: StepKind::Reveal, at_ms: 6100 }));
        assert!(!q(&it).reveal && !it.quiz_due(6000));
        it.apply(C::QuizTick, 6100).unwrap();
        assert!(q(&it).reveal);
        assert_eq!(q(&it).step, Some(Step { what: StepKind::Next, at_ms: 14100 }));
        it.apply(C::QuizTick, 14100).unwrap();
        assert_eq!((q(&it).index, q(&it).reveal, q(&it).step), (1, false, None));

        // Ninguém responde: espera o tempo (20 s) acabar.
        assert!(!it.quiz_due(14100 + 19_000));
        assert!(it.quiz_due(14100 + 20_000));
        it.apply(C::QuizTick, 34100).unwrap();
        // O operador mostra antes da contagem acabar: vale o dele e o automático segue dali.
        it.apply(C::QuizReveal, 35000).unwrap();
        it.apply(C::QuizTick, 35000).unwrap();
        assert_eq!(q(&it).step, Some(Step { what: StepKind::Next, at_ms: 43000 }));
        // Última pergunta: o automático termina no ranking final e para.
        it.apply(C::QuizTick, 43000).unwrap();
        assert!(q(&it).ranking);
        assert!(!it.quiz_due(1_000_000));

        // Manual: nada anda sozinho.
        it.apply(C::QuizGoto { index: 0 }, 50_000).unwrap();
        it.apply(C::QuizAuto { on: false }, 50_000).unwrap();
        assert!(!it.quiz_due(1_000_000));
        // Quiz novo mantém quem está com a página aberta.
        it.apply(C::QuizLoad { quiz: quiz() }, 60_000).unwrap();
        assert_eq!(q(&it).online.len(), 2);
        assert!(q(&it).feed.is_empty() && q(&it).scores.is_empty());
        // Quiz salvo antes dos campos novos continua abrindo.
        let old: QuizDef = serde_json::from_str(r#"{"title":"x","questions":[]}"#).unwrap();
        assert_eq!((old.seconds, old.auto, old.reveal_after, old.next_after), (40, false, 3, 10));
    }

    #[test]
    fn quiz_sounds_follow_the_screen() {
        use InteractiveCommand as C;
        let mut it = Interactive::default();
        let mut cues = QuizCues::default();
        it.apply(C::QuizLoad { quiz: QuizDef { auto: true, seconds: 40, ..quiz() } }, 0).unwrap();
        assert!(cues.update(&it, true, 0).is_empty(), "a primeira olhada só anota");
        // Alguém entrou na sala de espera: pop (uma vez).
        it.apply(C::QuizPresence { online: [("ana".to_string(), "Ana".to_string())].into() }, 100).unwrap();
        assert_eq!(cues.update(&it, true, 100), vec![Cue::Pop]);
        assert!(cues.update(&it, true, 200).is_empty());
        // Começou: passagem. Com tempo sobrando, o relógio fica quieto.
        it.apply(C::QuizNext, 1000).unwrap();
        assert_eq!(cues.update(&it, true, 1000), vec![Cue::Whoosh]);
        assert!(cues.update(&it, true, 20_000).is_empty());
        // Últimos 10 s: uma batida por segundo, tique e taque.
        assert_eq!(cues.update(&it, true, 31_001), vec![Cue::Tick]);
        assert!(cues.update(&it, true, 31_500).is_empty(), "o mesmo segundo não bate duas vezes");
        assert_eq!(cues.update(&it, true, 32_001), vec![Cue::Tock]);
        // Todos responderam: "Resposta em 3" bate 3, 2, 1 (sem perder a vez do tique), e a
        // resposta aparece com o plim.
        it.apply(C::QuizVote { voter: "ana".into(), name: "Ana".into(), option: 1 }, 32_500).unwrap();
        it.apply(C::QuizTick, 32_600).unwrap();
        assert_eq!(cues.update(&it, true, 32_600), vec![Cue::Tick]);
        assert_eq!(cues.update(&it, true, 33_700), vec![Cue::Tock]);
        assert_eq!(cues.update(&it, true, 34_700), vec![Cue::Tick]);
        it.apply(C::QuizTick, 35_600).unwrap();
        assert_eq!(cues.update(&it, true, 35_600), vec![Cue::Ding, Cue::Tock], "plim e a contagem da próxima (10)");
        // Última pergunta, depois o ranking final com a fanfarra.
        it.apply(C::QuizNext, 40_000).unwrap();
        assert_eq!(cues.update(&it, true, 40_000), vec![Cue::Whoosh]);
        it.apply(C::QuizNext, 41_000).unwrap();
        assert_eq!(cues.update(&it, true, 41_000), vec![Cue::Fanfare]);
        // Telão escondido (logo, preto): nada toca; ao voltar, só anota de novo.
        assert!(cues.update(&it, false, 42_000).is_empty());
        it.apply(C::QuizGoto { index: 0 }, 43_000).unwrap();
        assert!(cues.update(&it, true, 43_000).is_empty());
    }

    #[test]
    fn raffle_and_countdown() {
        let mut it = Interactive::default();
        assert!(it.apply(InteractiveCommand::RafflePick { pool: vec![], remove: true }, 0).is_err());
        let pool = vec!["Ana".into(), " ".into(), "Bia".into()];
        it.apply(InteractiveCommand::RafflePick { pool, remove: true }, 5).unwrap();
        it.apply(InteractiveCommand::RafflePick { pool: vec![], remove: true }, 6).unwrap();
        let r = it.raffle.as_ref().unwrap();
        assert!(r.pool.is_empty());
        let mut got = r.picked.clone();
        got.sort();
        assert_eq!(got, vec!["Ana", "Bia"]);
        assert!(it.apply(InteractiveCommand::RafflePick { pool: vec![], remove: true }, 7).is_err());

        it.apply(InteractiveCommand::CountdownStart { seconds: 600, title: "O culto começa em".into(), subtitle: String::new() }, 1000)
            .unwrap();
        assert_eq!(it.countdown.as_ref().unwrap().ends_ms, 601_000);
        assert_eq!(it.showing, Some(Showing::Countdown));

        // Pausada, o tempo não anda; +1 min e −1 min mexem no que falta.
        let left = |it: &Interactive, now| it.countdown.as_ref().unwrap().left_ms(now);
        it.apply(InteractiveCommand::CountdownPause { paused: true }, 101_000).unwrap();
        assert_eq!(left(&it, 500_000), 500_000);
        it.apply(InteractiveCommand::CountdownAdd { seconds: 60 }, 200_000).unwrap();
        assert_eq!(left(&it, 300_000), 560_000);
        assert_eq!(it.countdown.as_ref().unwrap().total_ms, 660_000);
        it.apply(InteractiveCommand::CountdownPause { paused: false }, 300_000).unwrap();
        assert_eq!(left(&it, 310_000), 550_000);
        it.apply(InteractiveCommand::CountdownAdd { seconds: -600 }, 310_000).unwrap();
        assert_eq!(left(&it, 310_000), 0, "não fica negativa");
        // Contagem salva antes dos campos novos continua abrindo.
        let old: Countdown = serde_json::from_str(r#"{"ends_ms":5,"title":"x"}"#).unwrap();
        assert_eq!((old.total_ms, old.paused_left_ms), (0, None));
        it.apply(InteractiveCommand::InteractiveShow { what: None }, 0).unwrap();
        assert_eq!(it.showing, None);
    }
}
