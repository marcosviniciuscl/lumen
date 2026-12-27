//! Central de notificações (o sino no cabeçalho do operador): celulares e telas
//! que conectam, transmissão, telões, erros e os recados do launcher. Guarda as
//! últimas em `avisos.json` (pasta de dados) e manda cada nova à janela do
//! operador (evento `notice`, com `toast` = também mostrar o balão).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager};

pub use crate::launch::Level;

/// Quantas ficam guardadas.
const KEEP: usize = 200;
/// O mesmo aviso repetido em menos que isso vira um só, com a contagem.
const SAME_MS: u64 = 60_000;
/// Celular que cai e volta nesse tempo não gera aviso (Wi-Fi oscilando).
const GRACE: Duration = Duration::from_secs(20);
/// Saiu e voltou (ou saiu de novo) em menos que isso: vai só para o sino, sem o balão (celular
/// com o app em segundo plano, que o Android acorda e congela o tempo todo).
const FLAP: Duration = Duration::from_secs(10 * 60);

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Notice {
    pub id: u64,
    pub at_ms: u64,
    pub level: Level,
    /// Assunto, para o ícone: `phone`, `screen`, `stream`, `media`, `launcher`,
    /// `crash`, `error`…
    pub kind: String,
    pub title: String,
    #[serde(default)]
    pub body: String,
    #[serde(default)]
    pub read: bool,
    #[serde(default = "one")]
    pub count: u32,
}

fn one() -> u32 {
    1
}

#[derive(Clone, Serialize)]
struct NoticeEvent<'a> {
    notice: &'a Notice,
    toast: bool,
}

/// Quem está conectado (tela pela rede), para avisar uma vez só.
#[derive(Default)]
struct Presence {
    count: u32,
    /// Muda a cada entrada e saída: a saída só é avisada se nada mudou depois.
    gen: u64,
    announced: bool,
    /// Quando a última saída foi avisada (para o vai e vem não encher a tela de balões).
    left_at: Option<Instant>,
}

impl Presence {
    /// Conectou. `Some(balão)` se é para avisar.
    fn arrive(&mut self, now: Instant) -> Option<bool> {
        self.count += 1;
        self.gen += 1;
        if self.count != 1 || self.announced {
            return None;
        }
        self.announced = true;
        Some(self.left_at.is_none_or(|t| now.duration_since(t) > FLAP))
    }

    /// A saída vai ser avisada (não voltou a tempo). Devolve se é com balão.
    fn leave(&mut self, now: Instant) -> bool {
        self.announced = false;
        let toast = self.left_at.is_none_or(|t| now.duration_since(t) > FLAP);
        self.left_at = Some(now);
        toast
    }
}

#[derive(Default)]
struct Inner {
    list: Vec<Notice>,
    next: u64,
    file: Option<PathBuf>,
    presence: HashMap<String, Presence>,
    /// Recados do launcher com balão, esperando a tela do operador aparecer.
    waiting: Vec<Notice>,
}

impl Inner {
    /// Acrescenta (ou soma ao último, se for igual e recente). Devolve o aviso.
    fn push(&mut self, at_ms: u64, level: Level, kind: &str, title: &str, body: &str) -> Notice {
        if let Some(last) = self.list.last_mut() {
            if last.kind == kind && last.title == title && last.body == body && at_ms.saturating_sub(last.at_ms) < SAME_MS {
                last.count += 1;
                last.at_ms = at_ms;
                last.read = false;
                return last.clone();
            }
        }
        self.next = self.next.max(self.list.iter().map(|n| n.id).max().unwrap_or(0)) + 1;
        let n = Notice { id: self.next, at_ms, level, kind: kind.into(), title: title.into(), body: body.into(), read: false, count: 1 };
        self.list.push(n.clone());
        if self.list.len() > KEEP {
            let extra = self.list.len() - KEEP;
            self.list.drain(..extra);
        }
        n
    }

    fn save(&self) {
        let Some(file) = &self.file else { return };
        let Ok(json) = serde_json::to_vec(&self.list) else { return };
        let tmp = file.with_extension("json.tmp");
        if std::fs::write(&tmp, json).and_then(|_| std::fs::rename(&tmp, file)).is_err() {
            tracing::warn!("não consegui gravar as notificações em {}", file.display());
        }
    }
}

#[derive(Default)]
pub struct Notices(Mutex<Inner>);

impl Notices {
    fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// Celular que conecta e sai não vai mais para o sino: tira os avisos disso que ficaram das versões
/// de antes, também os do celular no modo tela (a tela tem o nome dele).
fn drop_phone_traffic(list: &mut Vec<Notice>) {
    let quoted = |t: &str| t.split_once('“').and_then(|(_, r)| r.split_once('”')).map(|(name, _)| name.to_string());
    let traffic = |n: &Notice| n.title.ends_with(" desconectou") || n.title.contains(" conectou");
    let phones: Vec<String> = list.iter().filter(|n| n.kind == "phone" && traffic(n)).filter_map(|n| quoted(&n.title)).collect();
    list.retain(|n| !traffic(n) || !(n.kind == "phone" || n.kind == "screen" && quoted(&n.title).is_some_and(|q| phones.contains(&q))));
}

/// Lê as guardadas e os recados que o launcher deixou. Chamar no `setup`.
pub fn init(app: &AppHandle, data: &Path) {
    let file = data.join("avisos.json");
    let mut list: Vec<Notice> = std::fs::read(&file).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    drop_phone_traffic(&mut list);
    let st = app.state::<Notices>();
    let mut inner = st.lock();
    inner.next = list.iter().map(|n| n.id).max().unwrap_or(0);
    inner.list = list;
    inner.file = Some(file);
    let inbox = crate::launch::take_inbox(data);
    for m in &inbox {
        let n = inner.push(m.at_ms, m.level, &m.kind, &m.title, &m.body);
        if m.toast {
            inner.waiting.push(n);
        }
    }
    if !inbox.is_empty() {
        inner.save();
    }
}

/// A tela do operador apareceu: mostra o balão dos recados que pediam
/// (atualização que voltou atrás, arquivo baixado que já estava instalado…).
pub fn show_waiting(app: &AppHandle) {
    let Some(st) = app.try_state::<Notices>() else { return };
    let waiting = std::mem::take(&mut st.lock().waiting);
    if waiting.is_empty() {
        return;
    }
    // Um instante para a interface, que acabou de carregar, ouvir.
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(600));
        for n in &waiting {
            let _ = app.emit_to("main", "notice", NoticeEvent { notice: n, toast: true });
        }
    });
}

/// Nova notificação. `toast`: também aparece o balão na tela do operador.
pub fn add(app: &AppHandle, level: Level, kind: &str, title: &str, body: &str, toast: bool) {
    let Some(st) = app.try_state::<Notices>() else { return };
    let n = {
        let mut inner = st.lock();
        let n = inner.push(crate::launch::now_ms(), level, kind, title, body);
        inner.save();
        n
    };
    tracing::debug!(target: "lumen::tela", "notificação: {title} {body}");
    let _ = app.emit_to("main", "notice", NoticeEvent { notice: &n, toast });
}

/// Nova notificação cujo balão espera a tela do operador abrir de novo
/// (`show_waiting`): a tela caiu e está recarregando.
pub fn add_waiting(app: &AppHandle, level: Level, kind: &str, title: &str, body: &str) {
    let Some(st) = app.try_state::<Notices>() else { return };
    let mut inner = st.lock();
    let n = inner.push(crate::launch::now_ms(), level, kind, title, body);
    inner.save();
    inner.waiting.retain(|w| w.id != n.id);
    inner.waiting.push(n);
    tracing::debug!(target: "lumen::tela", "notificação (quando a tela voltar): {title} {body}");
}

/// Uma tela pela rede (TV, outro computador) conectou. Avisa só na primeira conexão e não de
/// novo se ele caiu e voltou logo.
pub fn arrived(app: &AppHandle, key: &str, level: Level, kind: &str, title: &str) {
    let Some(st) = app.try_state::<Notices>() else { return };
    let announce = st.lock().presence.entry(key.to_string()).or_default().arrive(Instant::now());
    if let Some(toast) = announce {
        add(app, level, kind, title, "", toast);
    }
}

/// Saiu. Só avisa se não voltar em alguns segundos.
pub fn left(app: &AppHandle, key: &str, level: Level, kind: &str, title: &str) {
    let Some(st) = app.try_state::<Notices>() else { return };
    let gen = {
        let mut inner = st.lock();
        let Some(p) = inner.presence.get_mut(key) else { return };
        p.count = p.count.saturating_sub(1);
        if p.count > 0 {
            return;
        }
        p.gen += 1;
        p.gen
    };
    let (app, key, kind, title) = (app.clone(), key.to_string(), kind.to_string(), title.to_string());
    std::thread::spawn(move || {
        std::thread::sleep(GRACE);
        let announce = {
            let st = app.state::<Notices>();
            let mut inner = st.lock();
            match inner.presence.get_mut(&key) {
                Some(p) if p.count == 0 && p.gen == gen && p.announced => Some(p.leave(Instant::now())),
                _ => None,
            }
        };
        if let Some(toast) = announce {
            add(&app, level, &kind, &title, "", toast);
        }
    });
}

#[tauri::command]
pub fn notices_list(st: tauri::State<Notices>) -> Vec<Notice> {
    st.lock().list.clone()
}

/// Marca todas como lidas (o painel foi aberto).
#[tauri::command]
pub fn notices_read(st: tauri::State<Notices>) {
    let mut inner = st.lock();
    if inner.list.iter().any(|n| !n.read) {
        inner.list.iter_mut().for_each(|n| n.read = true);
        inner.save();
    }
}

#[tauri::command]
pub fn notices_clear(st: tauri::State<Notices>) {
    let mut inner = st.lock();
    inner.list.clear();
    inner.save();
}

/// Notificação vinda da interface (ex.: um erro mostrado ao operador). Sem
/// balão: a interface já mostrou.
#[tauri::command]
pub fn notice_add(app: AppHandle, level: Level, kind: String, title: String, body: String) {
    add(&app, level, &kind, &title, &body, false);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_phone_traffic_leaves_the_bell() {
        let mut i = Inner::default();
        for (kind, title) in [
            ("phone", "“moto e32” conectou (pregador)"),
            ("phone", "“moto e32” desconectou"),
            ("screen", "Tela “moto e32” conectou pela rede"),
            ("phone", "Celular novo pareado: “moto e32”"),
            ("screen", "Tela “TV da entrada” desconectou"),
            ("screen", "Tela “Telão principal” não abriu"),
        ] {
            i.push(1_000, Level::Info, kind, title, "");
        }
        drop_phone_traffic(&mut i.list);
        let left: Vec<_> = i.list.iter().map(|n| n.title.as_str()).collect();
        assert_eq!(left, ["Celular novo pareado: “moto e32”", "Tela “TV da entrada” desconectou", "Tela “Telão principal” não abriu"]);
    }

    #[test]
    fn repeated_notice_becomes_one_with_count() {
        let mut i = Inner::default();
        let a = i.push(1_000, Level::Error, "error", "Falhou", "");
        let b = i.push(5_000, Level::Error, "error", "Falhou", "");
        assert_eq!(a.id, b.id);
        assert_eq!((i.list.len(), i.list[0].count, i.list[0].at_ms), (1, 2, 5_000));
        // Depois de um minuto, ou outro texto, é um aviso novo.
        i.push(70_000, Level::Error, "error", "Falhou", "");
        i.push(71_000, Level::Error, "error", "Outro", "");
        assert_eq!(i.list.iter().map(|n| n.id).collect::<Vec<_>>(), vec![1, 2, 3]);
    }

    #[test]
    fn coming_and_going_goes_only_to_the_bell() {
        let mut p = Presence::default();
        let t = Instant::now();
        assert_eq!(p.arrive(t), Some(true), "conectou: balão");
        assert_eq!(p.arrive(t), None, "segunda conexão do mesmo aparelho: nada");
        p.count = 0;
        assert!(p.leave(t + Duration::from_secs(30)), "primeira saída: balão");
        // Voltou e saiu de novo pouco depois: só o sino.
        assert_eq!(p.arrive(t + Duration::from_secs(90)), Some(false));
        p.count = 0;
        assert!(!p.leave(t + Duration::from_secs(120)));
        // Bem mais tarde: balão de novo.
        let later = t + Duration::from_secs(120) + FLAP + Duration::from_secs(1);
        assert_eq!(p.arrive(later), Some(true));
    }

    #[test]
    fn keeps_only_the_latest() {
        let mut i = Inner::default();
        for k in 0..(KEEP + 5) {
            i.push(k as u64 * SAME_MS, Level::Info, "phone", &format!("n{k}"), "");
        }
        assert_eq!(i.list.len(), KEEP);
        assert_eq!(i.list[0].title, "n5");
        assert_eq!(i.list.last().unwrap().id as usize, KEEP + 5, "ids continuam crescendo");
    }

    #[test]
    fn saved_and_read_back() {
        let dir = tempfile::tempdir().unwrap();
        let mut i = Inner { file: Some(dir.path().join("avisos.json")), ..Default::default() };
        i.push(1, Level::Ok, "phone", "Celular conectou", "Pedro");
        i.save();
        let back: Vec<Notice> = serde_json::from_slice(&std::fs::read(dir.path().join("avisos.json")).unwrap()).unwrap();
        assert_eq!(back, i.list);
    }
}
