//! Vigia de monitores: a cada segundo confere quais monitores estão ligados.
//!
//! - Projetor que sai: o telão dele fecha na hora. Sem isso o sistema leva a janela em tela cheia
//!   para a tela do notebook, cobrindo o operador.
//! - Projetor que volta, ou que é ligado depois de o Lumen abrir: o telão abre sozinho nele.
//! - Projetor de outro nome (outra igreja, outro cabo): o Telão principal sem o monitor dele abre
//!   no monitor novo, que passa a ser o dele.
//! - Monitor que mudou de lugar, ou janela que o sistema tirou do monitor dela: o telão volta. A
//!   conferência é sempre da janela, não só da lista de monitores: o projetor que pisca (some e
//!   volta em menos de 1 s) não muda a lista entre duas conferências.
//! - Telão fechado à mão com o projetor ligado não reabre (só quando o projetor reconectar).
//!
//! Também cerca os monitores com telão, para o mouse não passar para a projeção (`mouse.rs`).
//!
//! Também faz a abertura ao iniciar (a primeira conferência, depois que a janela do operador
//! aparece e o assistente inicial terminou).

use std::collections::{HashMap, HashSet};
use std::sync::Mutex;
use std::time::Duration;

use lumen_core::stage::OutputConfig;
use lumen_core::GeneralSettings;
use tauri::{AppHandle, Manager};

use crate::notices::Level;
use crate::AppState;

/// Um monitor ligado: nome (ex.: "HDMI-1-0") e onde fica na área de trabalho.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mon {
    pub name: String,
    pub x: i32,
    pub y: i32,
    pub w: u32,
    pub h: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    /// O monitor da tela sumiu: fecha (volta quando ele voltar).
    Close { id: String, monitor: String },
    /// Abre a tela no monitor dela, ou a põe de volta nele.
    Open { id: String, monitor: String, why: Why },
    /// O Telão principal abre num monitor novo, que passa a ser o dele.
    Adopt { id: String, monitor: String },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    /// Abertura do Lumen ("Abrir ao iniciar").
    Startup,
    /// O monitor apareceu (ligado agora ou voltou).
    Arrived,
    /// Já estava aberta: o monitor mudou de lugar ou a janela saiu dele.
    Moved,
    /// A janela saiu do monitor e não obedeceu ao pedido de voltar: fecha e abre de novo.
    Stuck,
}

/// O que o vigia sabe agora.
pub struct Seen<'a> {
    /// Monitores da conferência anterior; `None` na primeira (abertura do Lumen).
    pub before: Option<&'a [Mon]>,
    pub now: &'a [Mon],
    /// Monitor da janela do operador: telão em tela cheia ali o cobriria.
    pub operator: &'a str,
    /// Telas abertas agora.
    pub open: &'a HashSet<String>,
    /// Telas que o vigia fechou porque o monitor sumiu.
    pub waiting: &'a HashSet<String>,
    /// Telas abertas cuja janela está fora do monitor delas (o sistema levou) e como trazer de
    /// volta: `Why::Moved` ou `Why::Stuck`.
    pub strayed: &'a HashMap<String, Why>,
}

/// O que fazer com um telão que está (ou estava) fora do monitor dele.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Fix {
    /// Pede para a janela voltar.
    Move,
    /// Ela não obedeceu: fecha e abre de novo no monitor certo.
    Reopen,
    /// Nada resolveu: avisa o operador (e continua tentando, mais devagar).
    GiveUp,
    /// Voltou ao lugar.
    Back,
}

/// Acompanha um telão fora do monitor dele.
#[derive(Default)]
struct Stray {
    /// Conferências seguidas fora do lugar (uma só pode ser a janela ainda indo para lá).
    away: u8,
    /// Vezes que o Lumen já tentou trazer de volta.
    tries: u8,
}

impl Stray {
    fn check(&mut self, out: bool) -> Option<Fix> {
        if !out {
            let tried = self.tries > 0;
            *self = Self::default();
            return tried.then_some(Fix::Back);
        }
        self.away += 1;
        if self.away < 2 {
            return None;
        }
        self.away = 0;
        self.tries += 1;
        match self.tries {
            1 => Some(Fix::Move),
            2 | 3 => Some(Fix::Reopen),
            4 => Some(Fix::GiveUp),
            5..=18 => None,
            // A cada 30 s, mais uma vez.
            _ => {
                self.tries = 4;
                Some(Fix::Reopen)
            }
        }
    }
}

/// Decide o que fazer com as telas, comparando os monitores de antes com os de agora.
pub fn plan(outputs: &[OutputConfig], s: &Seen) -> Vec<Action> {
    let startup = s.before.is_none();
    let had = |name: &str| s.before.is_some_and(|b| b.iter().any(|m| m.name == name));
    let has = |name: &str| s.now.iter().any(|m| m.name == name);
    // Apareceu agora (na abertura, todos contam como novos).
    let arrived = |name: &str| startup || !had(name);
    let moved = |name: &str| {
        let old = s.before.and_then(|b| b.iter().find(|m| m.name == name));
        let new = s.now.iter().find(|m| m.name == name);
        matches!((old, new), (Some(a), Some(b)) if a != b)
    };
    let mut out = Vec::new();
    for o in outputs.iter().filter(|o| !o.network) {
        let Some(m) = o.monitor.as_deref() else { continue };
        let open = s.open.contains(&o.id);
        if !has(m) {
            // Sumiu com a tela aberta. Tela aberta sem o monitor de propósito (testar em casa,
            // numa janela) fica: o monitor não estava ligado antes.
            if open && had(m) {
                out.push(Action::Close { id: o.id.clone(), monitor: m.into() });
            }
            continue;
        }
        if m == s.operator {
            continue;
        }
        let why = if open {
            s.strayed.get(&o.id).copied().or(((!startup && arrived(m)) || moved(m)).then_some(Why::Moved))
        } else if arrived(m) && (o.auto_open || s.waiting.contains(&o.id)) {
            Some(if startup { Why::Startup } else { Why::Arrived })
        } else {
            None
        };
        if let Some(why) = why {
            out.push(Action::Open { id: o.id.clone(), monitor: m.into(), why });
        }
    }
    // Telão principal sem o monitor dele: usa um monitor novo que não é o do operador nem de
    // outra tela (projetor de outro nome). Notebook sozinho nunca entra aqui.
    if let Some(main) = outputs.iter().find(|o| o.id == "main" && !o.network) {
        let own = main.monitor.as_deref().is_some_and(has);
        if !own && s.now.len() >= 2 && (main.auto_open || s.waiting.contains(&main.id)) {
            let taken: HashSet<&str> =
                outputs.iter().filter(|o| o.id != main.id && !o.network).filter_map(|o| o.monitor.as_deref()).collect();
            if let Some(m) = s.now.iter().find(|m| arrived(&m.name) && m.name != s.operator && !taken.contains(m.name.as_str())) {
                out.push(Action::Adopt { id: main.id.clone(), monitor: m.name.clone() });
            }
        }
    }
    out
}

/// Monitores ligados agora (sem nome: "Tela N", como em Telas e saídas).
fn monitors(app: &AppHandle) -> Option<Vec<Mon>> {
    let list = app.available_monitors().ok()?;
    Some(
        list.iter()
            .enumerate()
            .map(|(i, m)| Mon {
                name: m.name().cloned().unwrap_or_else(|| format!("Tela {}", i + 1)),
                x: m.position().x,
                y: m.position().y,
                w: m.size().width,
                h: m.size().height,
            })
            .collect(),
    )
}

/// Nome do monitor onde a janela está (pela posição; o sistema não diz o nome direto).
fn window_monitor(w: &tauri::WebviewWindow, now: &[Mon]) -> Option<String> {
    let m = w.current_monitor().ok()??;
    let (p, z) = (m.position(), m.size());
    now.iter().find(|n| n.x == p.x && n.y == p.y && n.w == z.width && n.h == z.height).map(|n| n.name.clone())
}

/// Nome do monitor onde o telão nativo está, como em `monitors`.
fn place_monitor(at: &crate::native::Target, now: &[Mon]) -> Option<String> {
    now.iter()
        .find(|n| at.name.as_ref() == Some(&n.name))
        .or_else(|| now.iter().find(|n| (n.x, n.y) == at.position))
        .map(|n| n.name.clone())
}

/// Monitores onde o mouse não deve entrar: os que têm telão em tela cheia, nunca o do operador
/// (telão que o sistema levou para lá prenderia o mouse do lado de fora da própria tela).
fn fenced(places: &HashMap<String, crate::native::Place>, now: &[Mon], operator: &str) -> Vec<crate::mouse::Area> {
    places
        .values()
        .filter(|p| p.full && place_monitor(&p.monitor, now).is_some_and(|m| m != operator))
        .map(|p| (p.monitor.position, p.size))
        .collect()
}

/// Liga o vigia (uma thread; confere a cada segundo).
pub fn start(app: &AppHandle) {
    let app = app.clone();
    std::thread::Builder::new()
        .name("monitores".into())
        .spawn(move || watch(app))
        .ok();
}

/// Telões esperando o monitor deles voltar (para a barra de status).
static WAITING: Mutex<Vec<String>> = Mutex::new(Vec::new());

pub fn waiting() -> Vec<String> {
    WAITING.lock().map(|w| w.clone()).unwrap_or_default()
}

fn watch(app: AppHandle) {
    let mut last: Option<Vec<Mon>> = None;
    let mut waiting: HashSet<String> = HashSet::new();
    let mut stray: HashMap<String, Stray> = HashMap::new();
    let mut operator_was: Option<String> = None;
    let mut ready = false;
    loop {
        std::thread::sleep(Duration::from_secs(1));
        // Só depois que a janela do operador apareceu e o assistente inicial terminou.
        if !ready {
            let setup = GeneralSettings::load(&app.state::<AppState>().engine.db()).unwrap_or_default().setup_done;
            ready = setup && crate::main_window::is_shown(&app);
            if !ready {
                continue;
            }
        }
        let Some(now) = monitors(&app) else { continue };
        let Some(operator) = app
            .get_webview_window("main")
            .and_then(|w| window_monitor(&w, &now))
            // O sistema não soube dizer: vale o de antes, se ainda está ligado (não deixa de conferir).
            .or_else(|| operator_was.take().filter(|o| now.iter().any(|n| &n.name == o)))
        else {
            continue;
        };
        operator_was = Some(operator.clone());
        let open: HashSet<String> = crate::screens::open_screens(app.clone()).into_iter().collect();
        if last.as_deref() == Some(now.as_slice()) && open.is_empty() && waiting.is_empty() {
            crate::mouse::fence(vec![], Default::default());
            continue;
        }
        let outputs = crate::screens::outputs(&app.state::<AppState>());
        // Janela fora do monitor dela: pergunta ao sistema onde cada uma está.
        let mut strayed = HashMap::new();
        stray.retain(|id, _| open.contains(id));
        let found = app.state::<crate::native::Native>().places();
        // Telão em tela cheia no projetor: o mouse não entra lá. (Sem resposta, fica como estava.)
        if let Some(p) = &found {
            let keep = GeneralSettings::load(&app.state::<AppState>().engine.db()).unwrap_or_default().keep_mouse_out;
            let home = now.iter().find(|n| n.name == operator).map(|n| ((n.x, n.y), (n.w, n.h))).unwrap_or_default();
            crate::mouse::fence(if keep { fenced(p, &now, &operator) } else { vec![] }, home);
        }
        let places = found.unwrap_or_default();
        for o in outputs.iter().filter(|o| open.contains(&o.id) && !o.network) {
            let Some(m) = o.monitor.as_deref().filter(|m| *m != operator && now.iter().any(|n| n.name == *m)) else { continue };
            let on = match places.get(&o.id) {
                Some(at) => place_monitor(&at.monitor, &now),
                None => app.get_webview_window(&crate::screens::label_for(&o.id)).and_then(|w| window_monitor(&w, &now)),
            };
            // Não deu para saber: não conta nem como fora nem como de volta.
            let Some(on) = on else { continue };
            let Some(fix) = stray.entry(o.id.clone()).or_default().check(on != m) else { continue };
            tracing::debug!(target: "lumen::telao", "“{}” está em {on}, o monitor dele é {m}: {fix:?}", o.name);
            match fix {
                Fix::Move => {
                    strayed.insert(o.id.clone(), Why::Moved);
                }
                Fix::Reopen => {
                    strayed.insert(o.id.clone(), Why::Stuck);
                }
                Fix::GiveUp => crate::notices::add(
                    &app,
                    Level::Error,
                    "screen",
                    "Telão no monitor errado",
                    &format!("“{}” está em {on} e não voltou para {m}. Feche-o (Esc) e abra de novo em Telas.", o.name),
                    true,
                ),
                Fix::Back => crate::notices::add(
                    &app,
                    Level::Ok,
                    "screen",
                    "Telão de volta ao projetor",
                    &format!("O sistema tinha levado “{}” para outro monitor. O Lumen o pôs de volta em {m}.", o.name),
                    true,
                ),
            }
        }
        if last.as_deref() != Some(now.as_slice()) {
            tracing::debug!(
                target: "lumen::telao",
                "monitores: {} (operador em {operator})",
                now.iter().map(|m| format!("{} {}x{}+{}+{}", m.name, m.w, m.h, m.x, m.y)).collect::<Vec<_>>().join(", ")
            );
        }
        let seen = Seen { before: last.as_deref(), now: &now, operator: &operator, open: &open, waiting: &waiting, strayed: &strayed };
        for action in plan(&outputs, &seen) {
            run(&app, &outputs, &action, &mut waiting);
            // Aberto agora: a contagem recomeça (a de quem está sendo trazido de volta continua).
            if let Action::Open { id, why: Why::Startup | Why::Arrived, .. } | Action::Adopt { id, .. } = &action {
                stray.remove(id);
            }
        }
        waiting.retain(|id| outputs.iter().any(|o| &o.id == id));
        if let Ok(mut w) = WAITING.lock() {
            *w = waiting.iter().cloned().collect();
        }
        last = Some(now);
    }
}

/// Abre a tela no monitor dela (aberta, só vai para lá). `Why::Stuck`: fecha antes.
fn open_or_reopen(app: &AppHandle, id: &str, why: Why) -> Result<bool, String> {
    if why == Why::Stuck {
        crate::screens::close_screen(app.clone(), id.to_string())?;
        for _ in 0..40 {
            if !crate::screens::open_screens(app.clone()).iter().any(|o| o == id) {
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }
    crate::screens::open_screen(app.clone(), id.to_string())
}

fn run(app: &AppHandle, outputs: &[OutputConfig], action: &Action, waiting: &mut HashSet<String>) {
    let name = |id: &str| outputs.iter().find(|o| o.id == id).map(|o| o.name.clone()).unwrap_or_else(|| id.to_string());
    tracing::debug!(target: "lumen::telao", "vigia de monitores: {action:?}");
    match action {
        Action::Close { id, monitor } => {
            if let Err(e) = crate::screens::close_screen(app.clone(), id.clone()) {
                tracing::warn!("fechar a tela {id}: {e}");
            }
            waiting.insert(id.clone());
            crate::notices::add(
                app,
                Level::Warn,
                "screen",
                "Projetor desconectado",
                &format!("“{}” fechou porque o monitor {monitor} sumiu. Volta sozinho quando ele voltar.", name(id)),
                true,
            );
        }
        Action::Open { id, monitor, why } => match open_or_reopen(app, id, *why) {
            Ok(_) => {
                waiting.remove(id);
                if *why == Why::Arrived {
                    crate::notices::add(
                        app,
                        Level::Ok,
                        "screen",
                        "Projetor conectado",
                        &format!("“{}” abriu em {monitor}.", name(id)),
                        true,
                    );
                }
            }
            Err(e) => tracing::warn!("abrir a tela {id} em {monitor}: {e}"),
        },
        Action::Adopt { id, monitor } => {
            let mut list = outputs.to_vec();
            if let Some(o) = list.iter_mut().find(|o| &o.id == id) {
                o.monitor = Some(monitor.clone());
            }
            if let Err(e) = crate::screens::set_outputs(app.clone(), list) {
                tracing::warn!("guardar o monitor {monitor} na tela {id}: {e}");
                return;
            }
            match crate::screens::open_screen(app.clone(), id.clone()) {
                Ok(_) => {
                    waiting.remove(id);
                    crate::notices::add(
                        app,
                        Level::Ok,
                        "screen",
                        "Projetor conectado",
                        &format!("“{}” abriu em {monitor}, que agora é o monitor dele (Telas e saídas).", name(id)),
                        true,
                    );
                }
                Err(e) => tracing::warn!("abrir a tela {id} em {monitor}: {e}"),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mon(name: &str, x: i32) -> Mon {
        Mon { name: name.into(), x, y: 0, w: 1920, h: 1080 }
    }

    fn screen(id: &str, monitor: Option<&str>, auto_open: bool) -> OutputConfig {
        OutputConfig { id: id.into(), name: id.into(), monitor: monitor.map(Into::into), auto_open, ..Default::default() }
    }

    fn set(ids: &[&str]) -> HashSet<String> {
        ids.iter().map(|s| s.to_string()).collect()
    }

    fn run_plan(outputs: &[OutputConfig], before: Option<&[Mon]>, now: &[Mon], open: &[&str], waiting: &[&str]) -> Vec<Action> {
        let (open, waiting, strayed) = (set(open), set(waiting), HashMap::new());
        plan(outputs, &Seen { before, now, operator: "eDP-1", open: &open, waiting: &waiting, strayed: &strayed })
    }

    fn open(id: &str, monitor: &str, why: Why) -> Action {
        Action::Open { id: id.into(), monitor: monitor.into(), why }
    }

    #[test]
    fn projector_that_leaves_closes_the_screen_and_comes_back() {
        let outs = [screen("main", Some("HDMI-1-0"), true)];
        let two = [mon("eDP-1", 0), mon("HDMI-1-0", 1920)];
        let one = [mon("eDP-1", 0)];
        // Saiu com o telão aberto: fecha (o sistema o levaria para a tela do operador).
        assert_eq!(
            run_plan(&outs, Some(&two), &one, &["main"], &[]),
            vec![Action::Close { id: "main".into(), monitor: "HDMI-1-0".into() }]
        );
        // Voltou: abre de novo (estava esperando).
        assert_eq!(run_plan(&outs, Some(&one), &two, &[], &["main"]), vec![open("main", "HDMI-1-0", Why::Arrived)]);
        // Sem "Abrir ao iniciar" e sem estar esperando: não abre sozinho.
        let manual = [screen("main", Some("HDMI-1-0"), false)];
        assert!(run_plan(&manual, Some(&one), &two, &[], &[]).is_empty());
        assert_eq!(run_plan(&manual, Some(&one), &two, &[], &["main"]), vec![open("main", "HDMI-1-0", Why::Arrived)]);
    }

    #[test]
    fn projector_plugged_after_the_lumen_opened_gets_the_screen() {
        let outs = [screen("main", Some("HDMI-1-0"), true)];
        let one = [mon("eDP-1", 0)];
        let two = [mon("eDP-1", 0), mon("HDMI-1-0", 1920)];
        // Abriu só com o notebook: nada.
        assert!(run_plan(&outs, None, &one, &[], &[]).is_empty());
        assert_eq!(run_plan(&outs, Some(&one), &two, &[], &[]), vec![open("main", "HDMI-1-0", Why::Arrived)]);
        // Abriu com o projetor ligado: abre ao iniciar.
        assert_eq!(run_plan(&outs, None, &two, &[], &[]), vec![open("main", "HDMI-1-0", Why::Startup)]);
    }

    #[test]
    fn closed_by_hand_stays_closed() {
        let outs = [screen("main", Some("HDMI-1-0"), true)];
        let two = [mon("eDP-1", 0), mon("HDMI-1-0", 1920)];
        assert!(run_plan(&outs, Some(&two), &two, &[], &[]).is_empty());
        // Aberto numa janela sem o monitor ligado (teste em casa): não fecha.
        let one = [mon("eDP-1", 0)];
        assert!(run_plan(&outs, Some(&one), &one, &["main"], &[]).is_empty());
    }

    #[test]
    fn moved_or_strayed_screen_goes_back() {
        let outs = [screen("main", Some("HDMI-1-0"), true)];
        let right = [mon("eDP-1", 0), mon("HDMI-1-0", 1920)];
        let left = [mon("HDMI-1-0", 0), mon("eDP-1", 1920)];
        assert_eq!(run_plan(&outs, Some(&right), &left, &["main"], &[]), vec![open("main", "HDMI-1-0", Why::Moved)]);
        // Nada mudou, mas o sistema levou a janela para outro monitor.
        for why in [Why::Moved, Why::Stuck] {
            let (o, w, s) = (set(&["main"]), set(&[]), HashMap::from([("main".to_string(), why)]));
            let seen = Seen { before: Some(&right), now: &right, operator: "eDP-1", open: &o, waiting: &w, strayed: &s };
            assert_eq!(plan(&outs, &seen), vec![open("main", "HDMI-1-0", why)]);
        }
    }

    /// O divisor HDMI religado: o monitor some e volta em 0,3 s, a lista não muda, mas a janela
    /// ficou na tela do operador.
    #[test]
    fn stray_screen_is_brought_back_then_reopened_then_reported() {
        let mut s = Stray::default();
        assert_eq!(s.check(false), None);
        // Uma vez fora pode ser a janela ainda indo para o lugar.
        assert_eq!(s.check(true), None);
        assert_eq!(s.check(true), Some(Fix::Move));
        assert_eq!(s.check(false), Some(Fix::Back), "voltou: avisa uma vez");
        assert_eq!(s.check(false), None);

        // Não obedece: reabre duas vezes, avisa uma e segue tentando de 30 em 30 s.
        let all: Vec<Fix> = (0..128).filter_map(|_| s.check(true)).collect();
        assert_eq!(all[..4], [Fix::Move, Fix::Reopen, Fix::Reopen, Fix::GiveUp]);
        assert!(all[4..].iter().all(|f| *f == Fix::Reopen));
        assert_eq!(all[4..].len(), 4);
        assert_eq!(s.check(false), Some(Fix::Back));
    }

    #[test]
    fn native_window_is_found_by_name_then_by_position() {
        let two = [mon("eDP-1", 0), mon("HDMI-1-0", 1920)];
        let at = |name: Option<&str>, x| crate::native::Target { name: name.map(Into::into), position: (x, 0) };
        assert_eq!(place_monitor(&at(Some("HDMI-1-0"), 0), &two).as_deref(), Some("HDMI-1-0"));
        assert_eq!(place_monitor(&at(None, 0), &two).as_deref(), Some("eDP-1"));
        assert_eq!(place_monitor(&at(Some("outro"), 1920), &two).as_deref(), Some("HDMI-1-0"));
        assert_eq!(place_monitor(&at(None, 500), &two), None);
    }

    #[test]
    fn never_on_the_operator_monitor() {
        // Telão marcado no monitor onde está o operador: não abre sozinho em cima dele.
        let outs = [screen("main", Some("eDP-1"), true)];
        let two = [mon("eDP-1", 0), mon("HDMI-1-0", 1920)];
        let acts = run_plan(&outs, None, &two, &[], &[]);
        assert!(!acts.iter().any(|a| matches!(a, Action::Open { .. })));
        // O monitor marcado está ligado (é o do operador): não adota outro.
        assert!(acts.is_empty());
    }

    #[test]
    fn projector_with_another_name_is_adopted() {
        // Outra igreja: o telão era do HDMI-1-0; o projetor de lá é HDMI-1.
        let outs = [screen("main", Some("HDMI-1-0"), true), screen("retorno", Some("DP-1"), true)];
        let one = [mon("eDP-1", 0)];
        let two = [mon("eDP-1", 0), mon("HDMI-1", 1920)];
        assert_eq!(
            run_plan(&outs, Some(&one), &two, &[], &[]),
            vec![Action::Adopt { id: "main".into(), monitor: "HDMI-1".into() }]
        );
        // Telão sem monitor escolhido também adota, inclusive ao abrir o Lumen.
        let none = [screen("main", None, true)];
        assert_eq!(run_plan(&none, None, &two, &[], &[]), vec![Action::Adopt { id: "main".into(), monitor: "HDMI-1".into() }]);
        // Monitor de outra tela não serve; notebook sozinho nunca adota a própria tela.
        let three = [mon("eDP-1", 0), mon("DP-1", 1920)];
        assert_eq!(run_plan(&outs, Some(&one), &three, &[], &[]), vec![open("retorno", "DP-1", Why::Arrived)]);
        assert!(run_plan(&none, None, &one, &[], &[]).is_empty());
        // Já estava ligado antes (não é novo): não adota no meio do culto.
        assert!(run_plan(&outs, Some(&two), &two, &[], &[]).is_empty());
    }

    #[test]
    fn network_screens_are_left_alone() {
        let mut net = screen("tv", Some("HDMI-1-0"), true);
        net.network = true;
        let one = [mon("eDP-1", 0)];
        let two = [mon("eDP-1", 0), mon("HDMI-1-0", 1920)];
        assert!(run_plan(&[net.clone()], Some(&two), &one, &["tv"], &[]).is_empty());
        assert!(run_plan(&[net], Some(&one), &two, &[], &[]).is_empty());
    }

    #[test]
    fn mouse_is_kept_out_only_of_fullscreen_projectors() {
        let two = [mon("eDP-1", 0), mon("HDMI-1-0", 1920)];
        let at = |name: &str, x, full| {
            let monitor = crate::native::Target { name: Some(name.into()), position: (x, 0) };
            HashMap::from([("main".to_string(), crate::native::Place { monitor, size: (1920, 1080), full })])
        };
        assert_eq!(fenced(&at("HDMI-1-0", 1920, true), &two, "eDP-1"), vec![((1920, 0), (1920, 1080))]);
        // Numa janela comum (teste), ou levado para a tela do operador: o mouse anda livre.
        assert!(fenced(&at("HDMI-1-0", 1920, false), &two, "eDP-1").is_empty());
        assert!(fenced(&at("eDP-1", 0, true), &two, "eDP-1").is_empty());
        assert!(fenced(&HashMap::new(), &two, "eDP-1").is_empty());
    }
}
