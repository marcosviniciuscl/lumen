//! Sugestões automáticas: o Lumen percebe um problema e diz o que fazer, com um botão quando dá.
//! Só sugere: não muda nada sozinho. A lista vai à janela do operador (evento `suggestions`).

use std::sync::Mutex;
use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

/// Abaixo disto o disco está acabando; só some quando voltar a ter `DISK_OK`.
const DISK_LOW: f64 = 8.0;
const DISK_OK: f64 = 10.0;

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Suggestion {
    /// Um por problema: `telao:<saída>`, `webcam:<aparelho>`, `disco`.
    pub id: String,
    pub title: String,
    pub body: String,
    /// Para onde o botão leva: `scenes`, `perf` ou `media`.
    pub action: &'static str,
    pub label: &'static str,
}

#[derive(Default)]
struct Board {
    list: Vec<Suggestion>,
    /// "Agora não": fica escondida até o problema passar.
    dismissed: Vec<String>,
}

impl Board {
    /// Põe ou atualiza. `true` se a lista mudou.
    fn set(&mut self, s: Suggestion) -> bool {
        if self.dismissed.contains(&s.id) {
            return false;
        }
        match self.list.iter_mut().find(|x| x.id == s.id) {
            Some(x) if *x == s => false,
            Some(x) => {
                *x = s;
                true
            }
            None => {
                self.list.push(s);
                true
            }
        }
    }

    /// O problema passou.
    fn clear(&mut self, id: &str) -> bool {
        self.dismissed.retain(|d| d != id);
        let before = self.list.len();
        self.list.retain(|s| s.id != id);
        self.list.len() != before
    }

    fn dismiss(&mut self, id: &str) -> bool {
        if !self.list.iter().any(|s| s.id == id) {
            return false;
        }
        self.clear(id);
        self.dismissed.push(id.into());
        true
    }
}

#[derive(Default)]
pub struct Suggestions(Mutex<Board>);

fn change(app: &AppHandle, f: impl FnOnce(&mut Board) -> bool) {
    let Some(st) = app.try_state::<Suggestions>() else { return };
    let mut board = st.0.lock().unwrap_or_else(|e| e.into_inner());
    if f(&mut board) {
        let _ = app.emit_to("main", "suggestions", &board.list);
    }
}

pub fn set(app: &AppHandle, s: Suggestion) {
    tracing::debug!(target: "lumen::tela", "sugestão: {} {}", s.title, s.body);
    change(app, |b| b.set(s));
}

pub fn clear(app: &AppHandle, id: &str) {
    change(app, |b| b.clear(id));
}

#[tauri::command]
pub fn suggestions_list(st: tauri::State<Suggestions>) -> Vec<Suggestion> {
    st.0.lock().unwrap_or_else(|e| e.into_inner()).list.clone()
}

#[tauri::command]
pub fn suggestion_dismiss(app: AppHandle, id: String) {
    change(&app, |b| b.dismiss(&id));
}

/// O telão demora a desenhar quando o desenho médio quase não cabe no tempo de um quadro.
#[derive(Default)]
pub struct Pace {
    slow: u32,
    fine: u32,
}

impl Pace {
    /// Janelas de 10 s seguidas para avisar e para considerar resolvido.
    const SLOW: u32 = 2;
    const FINE: u32 = 3;
    /// Com menos quadros que isto a tela está quase parada: não diz nada.
    const ENOUGH: u32 = 100;

    /// Uma janela medida. `Some(true)` = avisar; `Some(false)` = passou.
    pub fn window(&mut self, frames: u32, average_ms: f64, fps_limit: u32) -> Option<bool> {
        if frames < Self::ENOUGH {
            return None;
        }
        let budget = 1000.0 / if fps_limit == 0 { 30 } else { fps_limit } as f64;
        if average_ms > budget * 0.9 {
            self.slow += 1;
            self.fine = 0;
        } else {
            self.fine += 1;
            self.slow = 0;
        }
        match (self.slow, self.fine) {
            (n, _) if n == Self::SLOW => Some(true),
            (_, n) if n == Self::FINE => Some(false),
            _ => None,
        }
    }
}

pub fn telao(app: &AppHandle, id: &str, name: &str, slow: bool) {
    let key = format!("telao:{id}");
    if !slow {
        return clear(app, &key);
    }
    set(app, Suggestion {
        id: key,
        title: format!("“{name}” está engasgando"),
        body: "O computador não está dando conta de desenhar. Tire fontes da cena, feche o navegador ou ligue o modo leve.".into(),
        action: "perf",
        label: "Ver desempenho",
    });
}

pub fn webcam(app: &AppHandle, device: &str, name: &str, faulty: bool) {
    let key = format!("webcam:{device}");
    if !faulty {
        return clear(app, &key);
    }
    set(app, Suggestion {
        id: key,
        title: format!("“{name}” está travando muito"),
        body: "Troque o cabo ou a porta USB, ou use outra câmera.".into(),
        action: "scenes",
        label: "Ver fontes",
    });
}

/// `None` = nem avisa nem tira (entre os dois limites).
fn disk_low(free_gb: f64) -> Option<bool> {
    (free_gb < DISK_LOW).then_some(true).or((free_gb >= DISK_OK).then_some(false))
}

fn check_disk(app: &AppHandle) {
    let Some(free) = crate::screens::disk_space(app).map(|(free, _)| free as f64 / 1e9) else { return };
    match disk_low(free) {
        Some(true) => set(app, Suggestion {
            id: "disco".into(),
            title: "O disco está acabando".into(),
            body: format!("Restam {free:.0} GB. Apague vídeos e imagens que não usa mais."),
            action: "media",
            label: "Ver mídias",
        }),
        Some(false) => clear(app, "disco"),
        None => {}
    }
}

/// Olha o disco de minuto em minuto.
pub fn start(app: &AppHandle) {
    let app = app.clone();
    let spawned = std::thread::Builder::new().name("sugestoes".into()).spawn(move || loop {
        check_disk(&app);
        std::thread::sleep(Duration::from_secs(60));
    });
    if let Err(e) = spawned {
        tracing::warn!("sugestões: {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn one(id: &str) -> Suggestion {
        Suggestion { id: id.into(), title: "t".into(), body: "b".into(), action: "media", label: "Ver" }
    }

    #[test]
    fn dismissed_stays_hidden_until_the_problem_passes() {
        let mut b = Board::default();
        assert!(b.set(one("disco")));
        assert!(!b.set(one("disco")), "igual não avisa de novo");
        assert!(b.dismiss("disco"));
        assert!(!b.set(one("disco")));
        b.clear("disco");
        assert!(b.set(one("disco")));
    }

    #[test]
    fn telao_warns_only_when_it_stays_slow() {
        let mut p = Pace::default();
        assert_eq!(p.window(600, 31.0, 30), None, "uma janela só é um tropeço");
        assert_eq!(p.window(600, 31.0, 30), Some(true));
        assert_eq!(p.window(3, 80.0, 30), None, "tela parada não conta");
        assert_eq!(p.window(300, 5.0, 30), None);
        assert_eq!(p.window(300, 5.0, 30), None);
        assert_eq!(p.window(300, 5.0, 30), Some(false));
        // 60 quadros por segundo tem menos tempo por quadro.
        let mut p = Pace::default();
        p.window(600, 16.0, 60);
        assert_eq!(p.window(600, 16.0, 60), Some(true));
    }

    #[test]
    fn disk_has_slack_between_warning_and_clearing() {
        assert_eq!(disk_low(3.0), Some(true));
        assert_eq!(disk_low(9.0), None);
        assert_eq!(disk_low(20.0), Some(false));
    }
}
