//! Ícone na bandeja do sistema (perto do relógio), com um menu curto para o
//! culto: abrir a janela, passar slides, limpar, tela preta, abrir ao ligar o
//! computador e sair.
//!
//! No Linux a bandeja usa o AppIndicator (`libayatana-appindicator3-1`). No
//! GNOME ela só aparece com a extensão "AppIndicator and KStatusNotifierItem
//! Support". Sem a biblioteca o programa segue sem ícone (não fecha).

use std::sync::Mutex;

use lumen_core::engine::Command;
use lumen_core::model::OutputMode;
use tauri::menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, Wry};

#[derive(Default)]
pub struct Tray {
    /// O ícone apareceu. Sem ele, fechar a janela sai do programa (senão o
    /// Lumen ficaria aberto sem jeito de voltar).
    pub ok: std::sync::atomic::AtomicBool,
    autostart: Mutex<Option<CheckMenuItem<Wry>>>,
}

/// Traz a janela do operador de volta (escondida na bandeja ou minimizada).
pub fn show_main(app: &AppHandle) {
    crate::main_window::reveal(app);
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

pub fn create(app: &AppHandle) {
    app.manage(Tray::default());
    // A biblioteca da bandeja falta em alguns Linux: o tray-icon entra em pânico.
    let built = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| build(app)));
    match built {
        Ok(Ok(())) => app.state::<Tray>().ok.store(true, std::sync::atomic::Ordering::Relaxed),
        Ok(Err(e)) => tracing::warn!("ícone da bandeja: {e}"),
        Err(_) => tracing::warn!("ícone da bandeja: biblioteca do sistema não encontrada (libayatana-appindicator3-1)"),
    }
}

fn build(app: &AppHandle) -> tauri::Result<()> {
    let item = |id: &str, text: &str| MenuItem::with_id(app, id, text, true, None::<&str>);
    let open = item("open", "Abrir o Lumen")?;
    let prev = item("prev", "Anterior")?;
    let next = item("next", "Próximo")?;
    let clear = item("clear", "Limpar o telão")?;
    let black = item("black", "Tela preta")?;
    let autostart = CheckMenuItem::with_id(app, "autostart", "Abrir ao ligar o computador", true, crate::autostart::enabled(), None::<&str>)?;
    let quit = item("quit", "Sair do Lumen")?;
    let menu = Menu::with_items(
        app,
        &[
            &open,
            &PredefinedMenuItem::separator(app)?,
            &prev,
            &next,
            &clear,
            &black,
            &PredefinedMenuItem::separator(app)?,
            &autostart,
            &PredefinedMenuItem::separator(app)?,
            &quit,
        ],
    )?;
    *app.state::<Tray>().autostart.lock().unwrap() = Some(autostart);

    let mut tray = TrayIconBuilder::with_id("lumen")
        .tooltip("Lumen")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(on_menu)
        .on_tray_icon_event(|tray, e| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
                show_main(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.build(app)?;
    Ok(())
}

fn on_menu(app: &AppHandle, e: MenuEvent) {
    let send = |cmd: Command| {
        if let Err(e) = app.state::<crate::AppState>().engine.apply(cmd) {
            tracing::warn!("bandeja: {e}");
        }
    };
    tracing::debug!(target: "lumen::bandeja", "menu da bandeja: {}", e.id().as_ref());
    match e.id().as_ref() {
        "open" => show_main(app),
        "prev" => send(Command::Prev),
        "next" => send(Command::Next),
        "clear" => send(Command::ClearLive),
        "black" => send(Command::ToggleMode { mode: OutputMode::Black }),
        "autostart" => {
            let on = !crate::autostart::enabled();
            if let Err(e) = crate::autostart::set(on) {
                tracing::warn!("abrir ao ligar: {e}");
            }
            let now = crate::autostart::enabled();
            sync_autostart(app, now);
            let _ = app.emit("autostart", now);
        }
        "quit" => crate::quit(app),
        _ => {}
    }
}

/// O ícone aparece de verdade? No Linux o painel precisa de um
/// StatusNotifierWatcher: o KDE, XFCE e Cinnamon têm; o GNOME só com a
/// extensão AppIndicator. Sem ele, esconder a janela deixaria o Lumen
/// invisível.
pub fn visible(app: &AppHandle) -> bool {
    let built = app.try_state::<Tray>().is_some_and(|t| t.ok.load(std::sync::atomic::Ordering::Relaxed));
    built && host_available()
}

#[cfg(target_os = "linux")]
fn host_available() -> bool {
    use dbus::blocking::Connection;
    let Ok(c) = Connection::new_session() else { return false };
    let p = c.with_proxy("org.freedesktop.DBus", "/org/freedesktop/DBus", std::time::Duration::from_millis(500));
    let r: Result<(bool,), _> = p.method_call("org.freedesktop.DBus", "NameHasOwner", ("org.kde.StatusNotifierWatcher",));
    r.is_ok_and(|(has,)| has)
}

#[cfg(not(target_os = "linux"))]
fn host_available() -> bool {
    true
}

/// Para Configurações › Geral avisar quando o ícone não tem onde aparecer.
#[tauri::command]
pub fn tray_visible(app: AppHandle) -> bool {
    visible(&app)
}

/// Marca (ou desmarca) "Abrir ao ligar o computador" no menu da bandeja.
pub fn sync_autostart(app: &AppHandle, on: bool) {
    if let Some(t) = app.try_state::<Tray>() {
        if let Some(item) = t.autostart.lock().unwrap().as_ref() {
            let _ = item.set_checked(on);
        }
    }
}
