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
}

fn secs() -> u32 {
    20
}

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
}

impl Quiz {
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
            QuizLoad { quiz } => {
                if quiz.questions.is_empty() {
                    return Err("o quiz precisa de pelo menos uma pergunta".into());
                }
                for q in &quiz.questions {
                    if q.options.len() < 2 || q.options.len() > 4 || q.correct as usize >= q.options.len() {
                        return Err(format!("pergunta “{}”: de 2 a 4 alternativas e uma certa", q.text));
                    }
                }
                self.quiz = Some(Quiz {
                    def: quiz,
                    index: 0,
                    started_ms: now,
                    reveal: false,
                    ranking: false,
                    votes: Default::default(),
                    names: Default::default(),
                    scores: Default::default(),
                });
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
                q.votes.clear();
                self.showing = Some(Showing::Quiz);
            }
            QuizNext => {
                let i = self.quiz.as_ref().ok_or("nenhum quiz aberto")?.index + 1;
                let total = self.quiz.as_ref().map(|q| q.def.questions.len()).unwrap_or(0);
                if i >= total {
                    // Acabaram as perguntas: mostra o ranking final.
                    let q = self.quiz.as_mut().unwrap();
                    if !q.reveal {
                        q.score();
                        q.reveal = true;
                    }
                    q.ranking = true;
                } else {
                    return self.apply(QuizGoto { index: i }, now);
                }
            }
            QuizReveal => {
                let q = self.quiz.as_mut().ok_or("nenhum quiz aberto")?;
                if !q.reveal {
                    q.score();
                    q.reveal = true;
                }
            }
            QuizRanking { on } => self.quiz.as_mut().ok_or("nenhum quiz aberto")?.ranking = on,
            QuizVote { voter, name, option } => {
                let q = self.quiz.as_mut().ok_or("nenhum quiz aberto")?;
                let n = q.question().map(|x| x.options.len()).unwrap_or(0);
                let late = now > q.started_ms + u64::from(q.def.seconds) * 1000;
                if q.reveal || late || option as usize >= n || voter.is_empty() {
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

#[cfg(test)]
mod tests {
    use super::*;

    fn quiz() -> QuizDef {
        QuizDef {
            title: "Heróis da fé".into(),
            seconds: 20,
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
