//! Não deixar o computador apagar a tela nem dormir enquanto o Lumen está
//! aberto (Configurações › Geral: `keep_screen_on` e `keep_awake`, ligados por
//! padrão). Numa reunião ninguém mexe no mouse por muito tempo, e a tela do
//! operador escurecer ou o computador suspender no meio do culto derruba tudo.
//!
//! - Linux: no GNOME, o pedido direto ao SessionManager pelo D-Bus, com o nome do
//!   programa ("lumen-desktop", o do atalho). Fora dele, o pedido do GTK
//!   (`gtk_application_inhibit`), que vai pelo portal do sistema (KDE e outros). O do
//!   GTK no GNOME saía sem nome ("[Invalid UTF-8]" na lista do sistema e um aviso do
//!   GLib ao abrir), porque a aplicação GTK do Tauri não tem id. Nada de fora. Vale
//!   até o Lumen fechar: se ele cair, o sistema esquece o pedido.
//! - Windows: `SetThreadExecutionState` na linha principal, que vive o tempo
//!   todo do programa.
//!
//! Fechar a tampa do notebook continua suspendendo (é escolha de quem fecha).

use std::sync::Mutex;

use lumen_core::settings::GeneralSettings;
use tauri::AppHandle;

/// O que pedir ao sistema.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Want {
    /// A tela não apaga (nem o descanso de tela entra).
    pub screen: bool,
    /// O computador não suspende nem hiberna sozinho.
    pub sleep: bool,
}

impl Want {
    pub fn from_settings(g: &GeneralSettings) -> Self {
        Self { screen: g.keep_screen_on, sleep: g.keep_awake }
    }
}

/// O último pedido feito (as configurações são gravadas a toda hora; só muda o
/// pedido quando as duas opções mudam).
static LAST: Mutex<Option<Want>> = Mutex::new(None);

/// Pede (ou desfaz o pedido) conforme as configurações.
pub fn apply(app: &AppHandle, g: &GeneralSettings) {
    let want = Want::from_settings(g);
    {
        let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
        if *last == Some(want) {
            return;
        }
        *last = Some(want);
    }
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        let ok = imp::apply(&handle, want);
        tracing::debug!(target: "lumen::config", "não apagar a tela: {} · não dormir: {} · aceito: {ok}", want.screen, want.sleep);
        if !ok && want != Want::default() {
            tracing::warn!("o sistema não aceitou o pedido para não apagar a tela nem dormir");
        }
    });
}

#[cfg(target_os = "linux")]
mod imp {
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::sync::Mutex;
    use std::time::Duration;

    use dbus::blocking::Connection;
    use gtk::prelude::*;
    use gtk::ApplicationInhibitFlags;
    use tauri::{AppHandle, Manager};

    use super::Want;

    /// O número do pedido que o GTK devolveu (0 = nenhum). Só a linha principal mexe.
    static COOKIE: AtomicU32 = AtomicU32::new(0);
    /// Pedido ao GNOME: a conexão fica aberta (fechou, o GNOME esquece o pedido) e o número dele.
    static GNOME: Mutex<Option<(Connection, u32)>> = Mutex::new(None);

    /// Aparece na lista do sistema ("o que está impedindo a suspensão").
    const REASON: &str = "O Lumen está aberto (telão da igreja)";
    /// O nome do atalho (lumen-desktop.desktop): o GNOME mostra o ícone e o nome do Lumen.
    const APP_ID: &str = "lumen-desktop";

    pub fn apply(app: &AppHandle, want: Want) -> bool {
        match gnome(want) {
            Some(ok) => ok,
            None => gtk_inhibit(app, want),
        }
    }

    /// `org.gnome.SessionManager.Inhibit`. `None`: não é GNOME (vai pelo GTK).
    fn proxy(c: &Connection) -> dbus::blocking::Proxy<'_, &Connection> {
        c.with_proxy("org.gnome.SessionManager", "/org/gnome/SessionManager", Duration::from_secs(2))
    }

    fn gnome(want: Want) -> Option<bool> {
        let mut cur = GNOME.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((conn, cookie)) = cur.take() {
            let _: Result<(), _> = proxy(&conn).method_call("org.gnome.SessionManager", "Uninhibit", (cookie,));
        }
        // 4 = suspender, 8 = ocioso (tela apaga, descanso de tela).
        let flags = if want.sleep { 4u32 } else { 0 } | if want.screen { 8 } else { 0 };
        let conn = Connection::new_session().ok()?;
        let has: Result<(bool,), _> = conn
            .with_proxy("org.freedesktop.DBus", "/org/freedesktop/DBus", Duration::from_millis(500))
            .method_call("org.freedesktop.DBus", "NameHasOwner", ("org.gnome.SessionManager",));
        if !has.is_ok_and(|(h,)| h) {
            return None;
        }
        if flags == 0 {
            return Some(true);
        }
        let r: Result<(u32,), _> = proxy(&conn).method_call("org.gnome.SessionManager", "Inhibit", (APP_ID, 0u32, REASON, flags));
        match r {
            Ok((cookie,)) => {
                *cur = Some((conn, cookie));
                Some(cookie != 0)
            }
            Err(e) => {
                tracing::debug!(target: "lumen::config", "GNOME recusou o pedido de não dormir: {e}");
                None
            }
        }
    }

    fn gtk_inhibit(app: &AppHandle, want: Want) -> bool {
        let Some(win) = app.get_webview_window("main") else { return false };
        let Ok(window) = win.gtk_window() else { return false };
        let Some(gapp) = window.application() else { return false };
        let old = COOKIE.swap(0, Ordering::Relaxed);
        if old != 0 {
            gapp.uninhibit(old);
        }
        let mut flags = ApplicationInhibitFlags::empty();
        if want.screen {
            flags |= ApplicationInhibitFlags::IDLE;
        }
        if want.sleep {
            flags |= ApplicationInhibitFlags::SUSPEND;
        }
        if flags.is_empty() {
            return true;
        }
        let cookie = gapp.inhibit(Some(&window), flags, Some(REASON));
        COOKIE.store(cookie, Ordering::Relaxed);
        cookie != 0
    }
}

#[cfg(windows)]
mod imp {
    use tauri::AppHandle;
    use windows::Win32::System::Power::{
        SetThreadExecutionState, ES_CONTINUOUS, ES_DISPLAY_REQUIRED, ES_SYSTEM_REQUIRED, EXECUTION_STATE,
    };

    use super::Want;

    /// Roda na linha principal: o pedido vale enquanto ela existir.
    pub fn apply(_app: &AppHandle, want: Want) -> bool {
        let mut flags = ES_CONTINUOUS.0;
        if want.screen {
            flags |= ES_DISPLAY_REQUIRED.0;
        }
        if want.sleep {
            flags |= ES_SYSTEM_REQUIRED.0;
        }
        // SAFETY: só troca o estado de energia desta linha; sem ponteiros.
        unsafe { SetThreadExecutionState(EXECUTION_STATE(flags)) }.0 != 0
    }
}

#[cfg(not(any(target_os = "linux", windows)))]
mod imp {
    use tauri::AppHandle;

    use super::Want;

    pub fn apply(_app: &AppHandle, _want: Want) -> bool {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_on_by_default() {
        assert_eq!(Want::from_settings(&GeneralSettings::default()), Want { screen: true, sleep: true });
        let g = GeneralSettings { keep_screen_on: false, ..Default::default() };
        assert_eq!(Want::from_settings(&g), Want { screen: false, sleep: true });
    }
}
