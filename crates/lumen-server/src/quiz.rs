//! Quiz pelo celular: a página de votação, quem está com ela aberta (a sala de espera do telão)
//! e a porta só do quiz, que o link público (túnel da Cloudflare) usa.
//!
//! - `GET /quiz`: a página (`quiz.html`, sem app).
//! - `GET /quiz/state?voter=&name=`: a pergunta de agora, sem a resposta certa até o operador
//!   mostrar. Com o nome, conta como conectado (a página pergunta a cada 1 s).
//! - `POST /quiz/vote`: o voto. `POST /quiz/leave`: fechou a página (saiu na hora).
//! - `GET /quiz/qr.svg` e `GET /quiz/link`: o QR e o endereço (o público, se o túnel está ligado).
//!
//! A porta pública atende só em 127.0.0.1 (quem chega é o túnel) e só tem a página, o estado,
//! o voto e a saída: controle, mídia, câmeras e o app ficam fora da internet.

use super::AppState;
use axum::{
    body::Bytes,
    extract::{DefaultBodyLimit, Query, State},
    http::{header, StatusCode},
    response::{IntoResponse, Redirect, Response},
    routing::{get, post},
    Router,
};
use lumen_core::interactive::{Interactive, Showing};
use lumen_core::{Command, Engine};
use serde::Deserialize;
use std::{
    collections::{BTreeMap, HashMap},
    sync::Mutex,
    time::{Duration, Instant},
};

/// Quem fica tanto tempo sem perguntar saiu (fechou a página, travou o celular).
pub const GONE: Duration = Duration::from_secs(10);
/// No máximo tantos participantes (com o link público, contra abuso).
const MAX_PEOPLE: usize = 500;

/// Quem está com a página aberta e o endereço público.
#[derive(Default)]
pub(crate) struct People {
    /// Participante → (nome, última pergunta).
    seen: Mutex<HashMap<String, (String, Instant)>>,
    /// Um de cada vez manda a lista ao motor (as entradas e saídas ficam na ordem certa).
    sync: Mutex<()>,
    /// Endereço público (túnel), quando ligado: o QR e o link usam ele.
    pub(crate) public_url: Mutex<Option<String>>,
    /// O link público está sendo criado: as telas mostram "Preparando o link…" no lugar do QR.
    pub(crate) preparing: std::sync::atomic::AtomicBool,
}

impl People {
    /// A página perguntou: está conectado. Quem é novo (ou trocou de nome) entra na hora.
    fn saw(&self, engine: &Engine, voter: &str, name: &str) {
        let voter: String = voter.chars().take(64).collect();
        let name: String = name.trim().chars().take(30).collect();
        if voter.is_empty() || name.is_empty() {
            return;
        }
        let changed = {
            let Ok(mut m) = self.seen.lock() else { return };
            let same = m.get(&voter).map(|(n, _)| *n == name);
            if same.is_none() && m.len() >= MAX_PEOPLE {
                return;
            }
            m.insert(voter, (name, Instant::now()));
            same != Some(true)
        };
        if changed {
            self.sync(engine);
        }
    }

    fn leave(&self, engine: &Engine, voter: &str) {
        let gone = self.seen.lock().map(|mut m| m.remove(voter).is_some()).unwrap_or(false);
        if gone {
            self.sync(engine);
        }
    }

    /// Tira quem sumiu e confere a lista do motor (o servidor chama a cada 1 s).
    pub(crate) fn prune(&self, engine: &Engine) {
        if let Ok(mut m) = self.seen.lock() {
            m.retain(|_, (_, at)| at.elapsed() < GONE);
        }
        self.sync(engine);
    }

    /// Manda ao motor quem está conectado, se mudou (quiz aberto depois também recebe).
    fn sync(&self, engine: &Engine) {
        let Ok(_one) = self.sync.lock() else { return };
        let want: BTreeMap<String, String> = self
            .seen
            .lock()
            .map(|m| m.iter().map(|(id, (name, _))| (id.clone(), name.clone())).collect())
            .unwrap_or_default();
        let same = engine.subscribe().borrow().interactive.quiz.as_ref().is_none_or(|q| q.online == want);
        if !same {
            if let Err(e) = engine.apply(Command::QuizPresence { online: want }) {
                tracing::warn!("presença do quiz: {e}");
            }
        }
    }
}

/// As rotas que o celular usa (na porta normal e na pública).
fn phone_routes() -> Router<AppState> {
    Router::new()
        .route("/quiz", get(|| async { ([(header::CONTENT_TYPE, "text/html; charset=utf-8")], include_str!("quiz.html")) }))
        .route("/quiz/state", get(state))
        .route("/quiz/vote", post(vote))
        .route("/quiz/leave", post(leave))
        .layer(DefaultBodyLimit::max(4096))
}

/// Rotas do quiz na porta normal: as do celular, o QR e o endereço para os telões.
pub(crate) fn routes() -> Router<AppState> {
    phone_routes().route("/quiz/qr.svg", get(qr)).route("/quiz/link", get(link))
}

/// A porta pública: só o que o celular precisa; o endereço sem caminho vai para a página.
pub(crate) fn public_router(st: AppState) -> Router {
    phone_routes()
        .route("/", get(|| async { Redirect::to("/quiz") }))
        .fallback(|| async { StatusCode::NOT_FOUND })
        .with_state(st)
}

#[derive(Deserialize)]
struct StateQuery {
    #[serde(default)]
    voter: String,
    #[serde(default)]
    name: String,
}

async fn state(State(st): State<AppState>, Query(q): Query<StateQuery>) -> Response {
    st.quiz.saw(&st.engine, &q.voter, &q.name);
    let now = lumen_core::engine::now_ms();
    let body = view(&st.engine.subscribe().borrow().interactive, &q.voter, now);
    ([(header::CACHE_CONTROL, "no-store")], axum::Json(body)).into_response()
}

/// O que a página do celular mostra agora.
fn view(it: &Interactive, voter: &str, now: u64) -> serde_json::Value {
    use serde_json::json;
    let Some(q) = it.quiz.as_ref().filter(|_| it.showing == Some(Showing::Quiz)) else {
        return json!({ "now_ms": now });
    };
    let (done, online) = q.answered();
    let points = q.scores.get(voter).copied();
    let mut v = json!({
        "now_ms": now, "title": q.def.title, "total": q.def.questions.len(), "online": online,
        "points": points,
    });
    if q.lobby {
        v["lobby"] = true.into();
        return v;
    }
    if q.ranking {
        v["ranking"] = true.into();
        // Lugar de quem pergunta: 1 + quantos têm mais pontos.
        if let Some(p) = points {
            v["place"] = (1 + q.scores.values().filter(|x| **x > p).count()).into();
        }
        return v;
    }
    let Some(x) = q.question() else { return v };
    let extra = json!({
        "index": q.index, "question": x.text, "options": x.options,
        "ends_ms": q.started_ms + u64::from(q.def.seconds) * 1000,
        "reveal": q.reveal, "correct": if q.reveal { Some(x.correct) } else { None },
        "answered": done, "step": q.step, "mine": q.votes.get(voter).map(|v| v.option),
    });
    if let (Some(v), serde_json::Value::Object(extra)) = (v.as_object_mut(), extra) {
        v.extend(extra);
    }
    v
}

#[derive(Deserialize)]
struct VoteBody {
    voter: String,
    name: String,
    option: u8,
}

async fn vote(State(st): State<AppState>, axum::Json(b): axum::Json<VoteBody>) -> Response {
    let voter: String = b.voter.chars().take(64).collect();
    // Votou: está conectado (e entra na lista, se ainda não estava).
    st.quiz.saw(&st.engine, &voter, &b.name);
    match st.engine.apply(Command::QuizVote { voter, name: b.name, option: b.option }) {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(e) => (StatusCode::CONFLICT, e.to_string()).into_response(),
    }
}

#[derive(Deserialize)]
struct LeaveBody {
    voter: String,
}

/// A página fechou (`sendBeacon`, que manda como texto): sai da sala na hora.
async fn leave(State(st): State<AppState>, body: Bytes) -> StatusCode {
    match serde_json::from_slice::<LeaveBody>(&body) {
        Ok(b) => {
            st.quiz.leave(&st.engine, &b.voter);
            StatusCode::NO_CONTENT
        }
        Err(_) => StatusCode::BAD_REQUEST,
    }
}

/// Endereço da página: o público, se o túnel está ligado; senão o que o telão usou para chegar.
fn url(st: &AppState, headers: &axum::http::HeaderMap) -> String {
    if let Some(u) = st.quiz.public_url.lock().ok().and_then(|u| u.clone()) {
        return u;
    }
    let host = headers.get(header::HOST).and_then(|h| h.to_str().ok()).unwrap_or("lumen.local");
    format!("http://{host}/quiz")
}

fn qr_svg(url: &str) -> Option<String> {
    let code = qrcode::QrCode::new(url).ok()?;
    Some(code.render::<qrcode::render::svg::Color>().min_dimensions(200, 200).quiet_zone(true).build())
}

async fn qr(State(st): State<AppState>, headers: axum::http::HeaderMap) -> Response {
    match qr_svg(&url(&st, &headers)) {
        Some(svg) => ([(header::CONTENT_TYPE, "image/svg+xml"), (header::CACHE_CONTROL, "no-store")], svg).into_response(),
        None => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

/// Endereço e QR juntos (telas pela rede). Com o link público sendo criado, nenhum dos dois.
async fn link(State(st): State<AppState>, headers: axum::http::HeaderMap) -> Response {
    let public = st.quiz.public_url.lock().ok().is_some_and(|u| u.is_some());
    let body = if !public && st.quiz.preparing.load(std::sync::atomic::Ordering::Relaxed) {
        serde_json::json!({ "url": null, "qr": null, "preparing": true })
    } else {
        let url = url(&st, &headers);
        let qr = qr_svg(&url);
        serde_json::json!({ "url": url, "qr": qr, "preparing": false })
    };
    ([(header::CACHE_CONTROL, "no-store")], axum::Json(body)).into_response()
}

#[cfg(test)]
mod tests {
    use super::*;
    use lumen_core::interactive::{Question, QuizDef};

    #[test]
    fn people_join_change_name_and_leave() {
        let engine = Engine::new(lumen_core::Db::open_in_memory().unwrap());
        let quiz = QuizDef {
            title: "T".into(),
            seconds: 20,
            auto: false,
            reveal_after: 3,
            next_after: 8,
            questions: vec![Question { text: "?".into(), options: vec!["a".into(), "b".into()], correct: 0 }],
        };
        let p = People::default();
        // Entrou antes de o quiz abrir: aparece quando ele abre (a conferência de cada segundo).
        p.saw(&engine, "v1", "Ana");
        p.saw(&engine, "v2", "  ");
        engine.apply(Command::QuizLoad { quiz }).unwrap();
        p.prune(&engine);
        let online = || engine.snapshot().interactive.quiz.unwrap().online;
        assert_eq!(online().into_iter().collect::<Vec<_>>(), vec![("v1".to_string(), "Ana".to_string())], "sem nome não conta");
        p.saw(&engine, "v2", "Bia");
        p.saw(&engine, "v1", "Ana Paula");
        assert_eq!(online().get("v1").map(String::as_str), Some("Ana Paula"));
        p.leave(&engine, "v2");
        assert_eq!(online().len(), 1);
        let feed = engine.snapshot().interactive.quiz.unwrap().feed;
        let names: Vec<_> = feed.iter().map(|f| (f.name.as_str(), f.joined)).collect();
        assert_eq!(names, vec![("Ana", true), ("Bia", true), ("Bia", false)], "trocar o nome não é sair e entrar");
    }
}
