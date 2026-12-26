//! Janela do operador: abre com o tamanho, o lugar e o "maximizada" da última
//! vez. Enquanto a interface carrega, ela fica escondida e a janelinha de
//! abertura (`splash.html`, janela "splash") mostra o que já carregou; quando a
//! interface avisa que está pronta (`app_ready`), a janela aparece inteira e a
//! janelinha fecha. Se a janelinha estiver perguntando se instala o Lumen
//! (AppImage solto), a janela espera a resposta.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::sync::Mutex;
use std::time::Duration;

use lumen_core::settings::Theme;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, WebviewWindow};

/// Se a interface não avisar que está pronta, a janela aparece assim mesmo.
const READY_TIMEOUT: Duration = Duration::from_secs(20);

/// Tamanho e lugar em pixels da tela. `x`/`y` faltam onde o sistema não diz a
/// posição (Wayland).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
struct Saved {
    x: Option<i32>,
    y: Option<i32>,
    width: u32,
    height: u32,
    maximized: bool,
}

#[derive(Default)]
pub struct MainWindow {
    /// Avisa a thread que grava, a cada janela movida ou redimensionada.
    saver: Mutex<Option<Sender<()>>>,
    /// O que a interface já carregou (para a janelinha de abertura).
    steps: Mutex<Vec<String>>,
    /// A janela já apareceu.
    shown: AtomicBool,
    /// Já era para aparecer, mas a janelinha estava perguntando.
    wanted: AtomicBool,
}

fn file(app: &AppHandle) -> Option<PathBuf> {
    app.path().app_data_dir().ok().map(|d| d.join("janela.json"))
}

fn load(app: &AppHandle) -> Option<Saved> {
    let text = std::fs::read_to_string(file(app)?).ok()?;
    serde_json::from_str(&text).ok()
}

/// Uma área de tela: canto e tamanho.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Area {
    x: i32,
    y: i32,
    width: u32,
    height: u32,
}

/// Onde pôr a janela salva nas telas de agora. Se a tela onde ela estava sumiu
/// (projetor desligado), volta para a primeira, centralizada; nunca maior que
/// a tela.
fn place(saved: Saved, screens: &[Area]) -> (Option<(i32, i32)>, (u32, u32)) {
    let overlap = |a: &Area, x: i32, y: i32| {
        let w = (a.x + a.width as i32).min(x + saved.width as i32) - a.x.max(x);
        let h = (a.y + a.height as i32).min(y + saved.height as i32) - a.y.max(y);
        i64::from(w.max(0)) * i64::from(h.max(0))
    };
    if let (Some(x), Some(y)) = (saved.x, saved.y) {
        // Pelo menos um pedaço bom à vista (a barra de título para arrastar).
        if let Some(a) = screens.iter().max_by_key(|a| overlap(a, x, y)).filter(|a| overlap(a, x, y) >= 200 * 100) {
            let size = (saved.width.min(a.width), saved.height.min(a.height));
            return (Some((x.clamp(a.x, a.x + (a.width - size.0) as i32), y.clamp(a.y, a.y + (a.height - size.1) as i32))), size);
        }
    }
    match screens.first() {
        Some(a) => {
            let size = (saved.width.min(a.width), saved.height.min(a.height));
            let pos = (a.x + ((a.width - size.0) / 2) as i32, a.y + ((a.height - size.1) / 2) as i32);
            (saved.x.map(|_| pos), size)
        }
        None => (None, (saved.width, saved.height)),
    }
}

/// Aplica o tamanho salvo, com a janela ainda escondida. Chamar no `setup`.
pub fn restore(app: &AppHandle, theme: Theme) {
    let Some(w) = app.get_webview_window("main") else { return };
    // Fundo do tema antes da página desenhar (não pisca escuro no tema claro).
    let light = match theme {
        Theme::Light => true,
        Theme::System => w.theme().is_ok_and(|t| t == tauri::Theme::Light),
        Theme::Dark => false,
    };
    if light {
        let _ = w.set_background_color(Some(tauri::window::Color(0xee, 0xf0, 0xf5, 0xff)));
        if let Some(splash) = app.get_webview_window("splash") {
            let _ = splash.set_background_color(Some(tauri::window::Color(0xff, 0xff, 0xff, 0xff)));
        }
    }
    if let Some(saved) = load(app) {
        let screens: Vec<Area> = w
            .available_monitors()
            .unwrap_or_default()
            .iter()
            .map(|m| {
                let r = m.work_area();
                Area { x: r.position.x, y: r.position.y, width: r.size.width, height: r.size.height }
            })
            .collect();
        let (pos, (width, height)) = place(saved, &screens);
        if width > 0 && height > 0 {
            let _ = w.set_size(PhysicalSize::new(width, height));
        }
        if let Some((x, y)) = pos {
            let _ = w.set_position(PhysicalPosition::new(x, y));
        }
        if saved.maximized {
            let _ = w.maximize();
        }
    }
    start_saver(app);
    arm_timeout(app);
}

/// Se a interface não avisar que carregou, a janela aparece assim mesmo.
fn arm_timeout(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(READY_TIMEOUT);
        if !app.state::<MainWindow>().shown.load(Ordering::Relaxed) {
            tracing::warn!("a interface não avisou que carregou: mostrando a janela assim mesmo");
            reveal(&app);
        }
    });
}

/// A janelinha parou de perguntar ("Agora não"): a janela aparece, se já era
/// a hora.
pub fn resume(app: &AppHandle) {
    if app.state::<MainWindow>().wanted.load(Ordering::Relaxed) {
        reveal(app);
    } else {
        arm_timeout(app);
    }
}

/// Mostra a janela do operador e fecha a janelinha de abertura.
/// A janela do operador já apareceu (o vigia de monitores só começa depois).
pub fn is_shown(app: &AppHandle) -> bool {
    app.try_state::<MainWindow>().is_some_and(|st| st.shown.load(Ordering::Relaxed))
}

pub fn reveal(app: &AppHandle) {
    let st = app.state::<MainWindow>();
    if crate::launcher_link::asking(app) {
        st.wanted.store(true, Ordering::Relaxed);
        return;
    }
    if st.shown.swap(true, Ordering::Relaxed) {
        // A tela caiu e abriu de novo (webview_guard.rs): o aviso aparece agora.
        crate::notices::show_waiting(app);
        return;
    }
    crate::launcher_link::ready(app);
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.set_focus();
    }
    crate::notices::show_waiting(app);
    // Um instante para a janela desenhar antes de a janelinha sumir.
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(200));
        if let Some(splash) = app.get_webview_window("splash") {
            let _ = splash.close();
        }
    });
}

/// A interface carregou uma parte ("ui", "settings", "state", "media").
#[tauri::command]
pub fn splash_step(app: AppHandle, step: String) {
    let steps = {
        let state = app.state::<MainWindow>();
        let mut steps = state.steps.lock().unwrap_or_else(|e| e.into_inner());
        if !steps.contains(&step) {
            steps.push(step);
        }
        steps.clone()
    };
    let _ = app.emit_to("splash", "splash", steps);
}

/// O que já carregou (a janelinha pergunta ao abrir).
#[tauri::command]
pub fn splash_state(app: AppHandle) -> Vec<String> {
    app.state::<MainWindow>().steps.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// A interface está pronta: a janela aparece.
#[tauri::command]
pub fn app_ready(app: AppHandle) {
    reveal(&app);
}

/// Grava meio segundo depois da última mudança (arrastar gera muitas).
fn start_saver(app: &AppHandle) {
    let (tx, rx) = channel::<()>();
    *app.state::<MainWindow>().saver.lock().unwrap_or_else(|e| e.into_inner()) = Some(tx);
    let app = app.clone();
    std::thread::spawn(move || {
        while rx.recv().is_ok() {
            loop {
                match rx.recv_timeout(Duration::from_millis(500)) {
                    Ok(()) => continue,
                    Err(RecvTimeoutError::Timeout) => break,
                    Err(RecvTimeoutError::Disconnected) => return,
                }
            }
            save(&app);
        }
    });
}

/// A janela mudou de tamanho ou de lugar.
pub fn changed(app: &AppHandle) {
    if let Some(tx) = app.state::<MainWindow>().saver.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
        let _ = tx.send(());
    }
}

/// Grava o tamanho de agora. Maximizada, guarda o tamanho de antes para
/// voltar a ele quando a pessoa tirar do maximizado.
pub fn save(app: &AppHandle) {
    let Some(w) = app.get_webview_window("main") else { return };
    let Some(next) = current(&w, load(app)) else { return };
    let Some(path) = file(app) else { return };
    if let Ok(text) = serde_json::to_string(&next) {
        if let Err(e) = std::fs::write(&path, text) {
            tracing::warn!("tamanho da janela não gravado: {e}");
        }
    }
}

fn current(w: &WebviewWindow, before: Option<Saved>) -> Option<Saved> {
    // Escondida (bandeja), minimizada ou em tela cheia: o tamanho não vale.
    if !w.is_visible().unwrap_or(false) || w.is_minimized().unwrap_or(false) || w.is_fullscreen().unwrap_or(false) {
        return None;
    }
    if w.is_maximized().unwrap_or(false) {
        let normal = before.unwrap_or(Saved { x: None, y: None, width: 1600, height: 960, maximized: true });
        return Some(Saved { maximized: true, ..normal });
    }
    let size = w.inner_size().ok()?;
    let pos = w.outer_position().ok();
    Some(Saved { x: pos.map(|p| p.x), y: pos.map(|p| p.y), width: size.width, height: size.height, maximized: false })
}

#[cfg(test)]
mod tests {
    use super::{place, Area, Saved};

    const FULL_HD: Area = Area { x: 0, y: 0, width: 1920, height: 1040 };
    const PROJECTOR: Area = Area { x: 1920, y: 0, width: 1280, height: 720 };

    fn saved(x: i32, y: i32, width: u32, height: u32) -> Saved {
        Saved { x: Some(x), y: Some(y), width, height, maximized: false }
    }

    #[test]
    fn comes_back_where_it_was() {
        assert_eq!(place(saved(100, 50, 1400, 900), &[FULL_HD]), (Some((100, 50)), (1400, 900)));
        assert_eq!(place(saved(2000, 10, 1200, 700), &[FULL_HD, PROJECTOR]), (Some((2000, 10)), (1200, 700)));
    }

    #[test]
    fn screen_gone_goes_to_the_first_centered() {
        assert_eq!(place(saved(2000, 10, 1200, 700), &[FULL_HD]), (Some((360, 170)), (1200, 700)));
    }

    #[test]
    fn never_bigger_than_the_screen_nor_out_of_it() {
        let small = Area { x: 0, y: 0, width: 1366, height: 728 };
        assert_eq!(place(saved(0, 0, 1600, 960), &[small]), (Some((0, 0)), (1366, 728)));
        // Meio para fora da tela: volta inteira para dentro.
        assert_eq!(place(saved(1500, 600, 1200, 720), &[FULL_HD]), (Some((720, 320)), (1200, 720)));
    }

    #[test]
    fn without_position_only_the_size() {
        let s = Saved { x: None, y: None, width: 1300, height: 800, maximized: true };
        assert_eq!(place(s, &[FULL_HD]), (None, (1300, 800)));
    }
}
