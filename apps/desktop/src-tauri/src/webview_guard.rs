//! Proteção das telas (operador e telões na versão web). No Linux, quem desenha
//! cada janela é um processo à parte do WebKit (o WebKitWebProcess); se ele cai
//! (aconteceu ao tocar um vídeo sem os plugins do GStreamer) ou trava, a janela
//! fica parada no último quadro para sempre. Aqui:
//! - caiu: abre a página de novo e avisa. Caiu de novo em menos de 1 min: abre
//!   sem tocar vídeo nem som na tela (fica a miniatura) até fechar o Lumen
//!   (`ui_recovery` diz isso à interface);
//! - travou (a página parou de dar sinal por 30 s com a janela à vista): fecha o
//!   processo dela, o que cai no caso de cima.
//!
//! O telão nativo e o som são do próprio Lumen: continuam no ar enquanto isso.
//! Se a tela do operador morrer e não voltar, o sinal de vida para o launcher
//! para (`main_page_ok`) e ele reabre o Lumen inteiro.
// Fora do Linux só fica o sinal de vida (o resto depende do WebKitGTK).
#![cfg_attr(not(target_os = "linux"), allow(dead_code))]

use std::collections::{HashMap, HashSet};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::Serialize;
use tauri::{AppHandle, Manager, Webview};

use crate::notices::{self, Level};

/// Duas quedas dentro deste tempo: abre sem vídeo.
const LOOP: Duration = Duration::from_secs(60);
/// Sem sinal da página por este tempo, com a janela à vista: travou.
const SILENT: Duration = Duration::from_secs(30);
/// Sem sinal da tela do operador por este tempo: o launcher deixa de receber o
/// sinal de vida (e reabre o Lumen depois de 1 min).
const PAGE_DEAD: Duration = Duration::from_secs(45);
/// De quanto em quanto tempo o vigia confere.
const CHECK_EVERY: Duration = Duration::from_secs(5);

#[derive(Default)]
pub struct Guard(Mutex<Inner>);

impl Guard {
    fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }
}

#[derive(Default)]
struct Inner {
    /// Páginas com o aviso de queda ligado.
    attached: HashSet<String>,
    crashes: HashMap<String, Vec<Instant>>,
    /// Abrem sem vídeo até fechar o Lumen.
    safe: HashSet<String>,
    /// Último sinal de vida de cada página (só as que já deram algum).
    alive: HashMap<String, Instant>,
}

impl Inner {
    /// Mais uma queda. Devolve se a página passa a abrir sem vídeo.
    fn crashed(&mut self, label: &str, now: Instant) -> bool {
        let list = self.crashes.entry(label.to_string()).or_default();
        list.retain(|t| now.duration_since(*t) < LOOP);
        list.push(now);
        if list.len() >= 2 {
            self.safe.insert(label.to_string());
        }
        // A página nova ganha um tempo para carregar antes de o vigia cobrar.
        if let Some(t) = self.alive.get_mut(label) {
            *t = now;
        }
        self.safe.contains(label)
    }

    /// Páginas que pararam de dar sinal. `visible` diz se a janela está à
    /// vista (escondida ou minimizada, o WebKit pode segurar os relógios da
    /// página: não conta, e o prazo recomeça quando ela aparece).
    fn silent(&mut self, now: Instant, visible: &HashMap<String, bool>) -> Vec<String> {
        let mut out = Vec::new();
        for (label, last) in self.alive.iter_mut() {
            if !visible.get(label).copied().unwrap_or(false) {
                *last = now;
            } else if now.duration_since(*last) > SILENT {
                out.push(label.clone());
                *last = now;
            }
        }
        out
    }

    fn forget(&mut self, label: &str) {
        self.attached.remove(label);
        self.alive.remove(label);
    }
}

/// Liga o aviso de queda numa página (chame a cada carregamento: liga uma vez).
pub fn attach(webview: &Webview) {
    let label = webview.label().to_string();
    let Some(guard) = webview.app_handle().try_state::<Guard>() else { return };
    let fresh = guard.lock().attached.insert(label.clone());
    #[cfg(windows)]
    if fresh {
        let app = webview.app_handle().clone();
        let _ = webview.with_webview(move |wv| {
            // SAFETY: chamado na linha da janela, com a página aberta.
            let done = unsafe { wv.controller().CoreWebView2().map_err(|e| e.to_string()).and_then(|core| edge(&core, app, label)) };
            if let Err(e) = done {
                tracing::warn!("a janela abriu sem a proteção da página: {e}");
            }
        });
    }
    #[cfg(target_os = "linux")]
    if fresh {
        let app = webview.app_handle().clone();
        let _ = webview.with_webview(move |wv| {
            use webkit2gtk::{WebProcessTerminationReason, WebViewExt};
            wv.inner().connect_web_process_terminated(move |view, reason| {
                let hung = reason == WebProcessTerminationReason::TerminatedByApi;
                terminated(&app, &label, hung);
                view.reload();
            });
        });
    }
}

/// Windows (WebView2): a página que cai abre de novo, e o MIDI dos atalhos entra sem perguntar (a
/// pergunta do Edge aparecia em inglês a cada abertura; as páginas daqui são só as do Lumen).
#[cfg(windows)]
unsafe fn edge(core: &webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2, app: AppHandle, label: String) -> Result<(), String> {
    use webview2_com::Microsoft::Web::WebView2::Win32::*;
    use webview2_com::{PermissionRequestedEventHandler, ProcessFailedEventHandler};
    let mut token = 0;
    let midi = PermissionRequestedEventHandler::create(Box::new(|_, args| {
        let Some(args) = args else { return Ok(()) };
        let mut kind = COREWEBVIEW2_PERMISSION_KIND::default();
        unsafe {
            args.PermissionKind(&mut kind)?;
            if kind == COREWEBVIEW2_PERMISSION_KIND_MIDI_SYSTEM_EXCLUSIVE_MESSAGES {
                args.SetState(COREWEBVIEW2_PERMISSION_STATE_ALLOW)?;
            }
        }
        Ok(())
    }));
    unsafe { core.add_PermissionRequested(&midi, &mut token) }.map_err(|e| e.to_string())?;
    let failed = ProcessFailedEventHandler::create(Box::new(move |view, args| {
        let (Some(view), Some(args)) = (view, args) else { return Ok(()) };
        let mut kind = COREWEBVIEW2_PROCESS_FAILED_KIND::default();
        unsafe { args.ProcessFailedKind(&mut kind)? };
        let hung = kind == COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_UNRESPONSIVE;
        if hung || kind == COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED {
            terminated(&app, &label, hung);
            unsafe { view.Reload()? };
        }
        Ok(())
    }));
    unsafe { core.add_ProcessFailed(&failed, &mut token) }.map_err(|e| e.to_string())
}

/// A tela do operador está viva: deu sinal há pouco, ainda não começou a dar ou
/// está escondida (aí os relógios da página podem estar parados).
pub fn main_page_ok(app: &AppHandle) -> bool {
    let Some(guard) = app.try_state::<Guard>() else { return true };
    let last = guard.lock().alive.get("main").copied();
    match last {
        Some(t) if t.elapsed() > PAGE_DEAD => !app
            .get_webview_window("main")
            .is_some_and(|w| w.is_visible().unwrap_or(false) && !w.is_minimized().unwrap_or(false)),
        _ => true,
    }
}

/// A janela fechou.
pub fn forget(app: &AppHandle, label: &str) {
    if let Some(guard) = app.try_state::<Guard>() {
        guard.lock().forget(label);
    }
}

fn terminated(app: &AppHandle, label: &str, hung: bool) {
    let Some(guard) = app.try_state::<Guard>() else { return };
    let safe = guard.lock().crashed(label, Instant::now());
    let why = if hung { "parou de responder" } else { "caiu" };
    tracing::error!(target: "lumen::falha", "a página da janela {label} {why}; abrindo de novo (sem vídeo: {safe})");
    let main = label == "main";
    let title = if main {
        format!("A tela do Lumen {why} e foi aberta de novo")
    } else {
        let name = app.get_webview_window(label).and_then(|w| w.title().ok()).unwrap_or_else(|| label.to_string());
        format!("O telão \"{name}\" {why} e foi aberto de novo")
    };
    let body = if safe {
        let place = if main { "na tela do operador" } else { "nele" };
        format!("Aconteceu de novo logo em seguida: os vídeos ficam parados {place} (aparece a miniatura) até fechar o Lumen.")
    } else if main {
        "O que estava no ar continua no telão.".to_string()
    } else {
        String::new()
    };
    if main {
        // A tela do operador está recarregando: o balão aparece quando ela
        // voltar (`app_ready` → `main_window::reveal`).
        notices::add_waiting(app, Level::Error, "tela", &title, &body);
    } else {
        notices::add(app, Level::Error, "tela", &title, &body, true);
    }
}

/// Vigia as páginas que dão sinal de vida (só no Linux: lá dá para fechar o
/// processo travado e a página volta sozinha).
pub fn start(app: &AppHandle) {
    #[cfg(target_os = "linux")]
    {
        let app = app.clone();
        let _ = std::thread::Builder::new().name("vigia-telas".into()).spawn(move || loop {
            std::thread::sleep(CHECK_EVERY);
            let Some(guard) = app.try_state::<Guard>() else { continue };
            // A janela é consultada fora da trava (a consulta passa pela linha
            // principal, que também usa a trava quando uma página cai).
            let labels: Vec<String> = guard.lock().alive.keys().cloned().collect();
            let visible: HashMap<String, bool> = labels
                .into_iter()
                .map(|l| {
                    let v = app.get_webview_window(&l).is_some_and(|w| {
                        w.is_visible().unwrap_or(false) && !w.is_minimized().unwrap_or(false)
                    });
                    (l, v)
                })
                .collect();
            let silent = guard.lock().silent(Instant::now(), &visible);
            for label in silent {
                tracing::error!(target: "lumen::falha", "a página da janela {label} parou de responder há {} s", SILENT.as_secs());
                if let Some(w) = app.get_webview_window(&label) {
                    let _ = w.with_webview(|wv| {
                        use webkit2gtk::WebViewExt;
                        wv.inner().terminate_web_process();
                    });
                }
            }
        });
    }
    #[cfg(not(target_os = "linux"))]
    let _ = app;
}

#[derive(Serialize)]
pub struct Recovery {
    /// Abrir sem tocar vídeo nem som na tela.
    safe: bool,
}

/// A página abriu: diz se ela deve abrir sem vídeo (caiu duas vezes seguidas).
#[tauri::command]
pub fn ui_recovery(webview: Webview, guard: tauri::State<Guard>) -> Recovery {
    Recovery { safe: guard.lock().safe.contains(webview.label()) }
}

/// Sinal de vida da página (a cada 3 s). Fora da linha principal: se ela estiver
/// ocupada, não é a página que travou.
#[tauri::command(async)]
pub fn ui_alive(webview: Webview, guard: tauri::State<Guard>) {
    guard.lock().alive.insert(webview.label().to_string(), Instant::now());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_crashes_in_a_row_open_without_video() {
        let mut g = Inner::default();
        let t = Instant::now();
        assert!(!g.crashed("main", t));
        assert!(g.crashed("main", t + Duration::from_secs(20)));
        // Cada janela conta as suas.
        assert!(!g.crashed("output-1", t + Duration::from_secs(20)));
    }

    #[test]
    fn crashes_far_apart_keep_the_video() {
        let mut g = Inner::default();
        let t = Instant::now();
        assert!(!g.crashed("main", t));
        assert!(!g.crashed("main", t + Duration::from_secs(90)));
        assert!(!g.crashed("main", t + Duration::from_secs(180)));
    }

    #[test]
    fn silent_page_only_counts_while_visible() {
        let mut g = Inner::default();
        let t = Instant::now();
        g.alive.insert("main".into(), t);
        let shown: HashMap<String, bool> = [("main".to_string(), true)].into();
        let hidden: HashMap<String, bool> = [("main".to_string(), false)].into();
        assert!(g.silent(t + Duration::from_secs(10), &shown).is_empty());
        // Escondida por muito tempo: não conta e o prazo recomeça ao aparecer.
        assert!(g.silent(t + Duration::from_secs(100), &hidden).is_empty());
        assert!(g.silent(t + Duration::from_secs(120), &shown).is_empty());
        assert_eq!(g.silent(t + Duration::from_secs(131), &shown), vec!["main".to_string()]);
        // Cobrou uma vez: espera de novo o prazo inteiro.
        assert!(g.silent(t + Duration::from_secs(140), &shown).is_empty());
        // A janela fechou: esquece.
        g.forget("main");
        assert!(g.silent(t + Duration::from_secs(400), &shown).is_empty());
    }

    #[test]
    fn a_crash_gives_the_new_page_time_to_load() {
        let mut g = Inner::default();
        let t = Instant::now();
        g.alive.insert("main".into(), t);
        g.crashed("main", t + Duration::from_secs(29));
        let shown: HashMap<String, bool> = [("main".to_string(), true)].into();
        assert!(g.silent(t + Duration::from_secs(45), &shown).is_empty());
    }
}
