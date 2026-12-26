//! Conversa com o launcher (`src/bin/lumen-launcher/`), quando foi ele que
//! abriu o Lumen: avisa que a tela abriu, manda sinais de vida (com os telões
//! abertos, para reabrir os mesmos se o Lumen cair), pede para instalar,
//! trocar ou remover o programa (AppImage) e cuida da atualização automática.
//! Sem launcher, nada aqui faz nada.

use std::io::{BufRead, BufReader, Write};
use std::net::{SocketAddr, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Mutex};
use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};

use crate::launch::{FromLauncher, Install, InstallState, ToLauncher, Update};
use crate::CmdResult;

/// De quanto em quanto tempo o Lumen dá sinal de vida.
const ALIVE_EVERY: Duration = Duration::from_secs(5);

#[derive(Default)]
pub struct Link {
    out: Mutex<Option<TcpStream>>,
    install: Mutex<Install>,
    update: Mutex<Update>,
    /// Quem espera a resposta de um pedido (instalar, remover…).
    reply: Mutex<Option<mpsc::Sender<FromLauncher>>>,
    /// A janelinha de abertura pergunta se instala: a janela do operador espera.
    asking: AtomicBool,
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

#[derive(Clone, Serialize)]
pub struct LauncherInfo {
    /// Aberto pelo launcher (que vigia quedas).
    supervised: bool,
    install: Install,
    update: Update,
}

fn info(link: &Link) -> LauncherInfo {
    LauncherInfo { supervised: lock(&link.out).is_some(), install: lock(&link.install).clone(), update: lock(&link.update).clone() }
}

/// A janelinha de abertura está perguntando se instala (ou atualiza).
pub fn asking(app: &AppHandle) -> bool {
    app.try_state::<Link>().is_some_and(|l| l.asking.load(Ordering::SeqCst))
}

/// Conecta ao launcher, se foi ele que abriu o Lumen. Chamar no `setup`.
pub fn connect(app: &AppHandle) {
    let Ok(v) = std::env::var(crate::launch::ENV) else { return };
    let Some((addr, token)) = v.split_once(' ') else { return };
    let Ok(addr) = addr.parse::<SocketAddr>() else { return };
    let stream = match TcpStream::connect_timeout(&addr, Duration::from_secs(2)) {
        Ok(s) => s,
        Err(e) => {
            tracing::warn!("launcher: não conectei ({e})");
            return;
        }
    };
    let Ok(reader) = stream.try_clone() else { return };
    *lock(&app.state::<Link>().out) = Some(stream);
    send(app, &ToLauncher::Hello { token: token.into(), version: env!("CARGO_PKG_VERSION").into() });
    tracing::info!("aberto pelo launcher: ele reabre o Lumen se cair");

    // A primeira resposta já: a janelinha de abertura precisa saber se pergunta.
    let mut reader = BufReader::new(reader);
    let _ = reader.get_ref().set_read_timeout(Some(Duration::from_secs(3)));
    let mut first = String::new();
    if reader.read_line(&mut first).is_ok() {
        handle(app, &first);
    }
    let _ = reader.get_ref().set_read_timeout(None);

    let handle_app = app.clone();
    std::thread::Builder::new()
        .name("lumen-launcher".into())
        .spawn(move || {
            for line in reader.lines() {
                let Ok(line) = line else { break };
                handle(&handle_app, &line);
            }
            tracing::warn!("launcher: o canal fechou");
            *lock(&handle_app.state::<Link>().out) = None;
        })
        .ok();

    // Sinal de vida: só se a linha principal (janelas, GTK) responder e a tela
    // do operador estiver viva (webview_guard.rs).
    let handle = app.clone();
    std::thread::Builder::new()
        .name("lumen-sinal-de-vida".into())
        .spawn(move || loop {
            std::thread::sleep(ALIVE_EVERY);
            let (tx, rx) = mpsc::channel();
            if handle
                .run_on_main_thread(move || {
                    let _ = tx.send(());
                })
                .is_err()
            {
                break;
            }
            if rx.recv_timeout(Duration::from_secs(10)).is_ok() {
                if !crate::webview_guard::main_page_ok(&handle) {
                    tracing::warn!(target: "lumen::falha", "a tela do operador não dá sinal: o launcher vai reabrir o Lumen");
                    continue;
                }
                let screens = crate::screens::open_screens(handle.clone());
                if !send(&handle, &ToLauncher::Alive { screens }) {
                    break;
                }
            }
        })
        .ok();
}

/// Uma linha vinda do launcher.
fn handle(app: &AppHandle, line: &str) {
    let Ok(msg) = serde_json::from_str::<FromLauncher>(line.trim()) else { return };
    let link = app.state::<Link>();
    match msg {
        FromLauncher::Welcome { install, update } => {
            link.asking.store(matches!(install.state, InstallState::Offer | InstallState::Upgrade), Ordering::SeqCst);
            *lock(&link.install) = install;
            *lock(&link.update) = update;
        }
        FromLauncher::Done { ref install, .. } => {
            *lock(&link.install) = install.clone();
            if let Some(tx) = lock(&link.reply).take() {
                let _ = tx.send(msg);
            }
        }
        FromLauncher::Update { update } => {
            *lock(&link.update) = update;
        }
        FromLauncher::Notice { item } => {
            crate::notices::add(app, item.level, &item.kind, &item.title, &item.body, item.toast);
            return;
        }
    }
    let _ = app.emit("launcher", info(&link));
}

fn send(app: &AppHandle, msg: &ToLauncher) -> bool {
    let Some(link) = app.try_state::<Link>() else { return false };
    let mut out = lock(&link.out);
    let Some(stream) = out.as_mut() else { return false };
    let Ok(line) = serde_json::to_string(msg) else { return false };
    if writeln!(stream, "{line}").is_err() {
        *out = None;
        return false;
    }
    true
}

/// A tela do operador abriu (`main_window::reveal`).
pub fn ready(app: &AppHandle) {
    send(app, &ToLauncher::Ready);
}

/// O operador mandou sair: não é queda.
pub fn bye(app: &AppHandle) {
    send(app, &ToLauncher::Bye);
}

/// Manda o pedido e espera a resposta (copiar o programa leva alguns segundos).
fn request(app: &AppHandle, msg: ToLauncher) -> CmdResult<Install> {
    let link = app.state::<Link>();
    let (tx, rx) = mpsc::channel();
    *lock(&link.reply) = Some(tx);
    if !send(app, &msg) {
        return Err("O Lumen não foi aberto pelo launcher.".into());
    }
    match rx.recv_timeout(Duration::from_secs(180)) {
        Ok(FromLauncher::Done { ok: true, install, .. }) => Ok(install),
        Ok(FromLauncher::Done { message, .. }) => Err(message),
        _ => Err("O launcher não respondeu.".into()),
    }
}

async fn ask(app: AppHandle, msg: ToLauncher) -> CmdResult<Install> {
    tauri::async_runtime::spawn_blocking(move || request(&app, msg)).await.map_err(crate::err)?
}

#[tauri::command]
pub fn launcher_info(st: State<Link>) -> LauncherInfo {
    info(&st)
}

fn tell(app: &AppHandle, msg: ToLauncher) -> CmdResult<()> {
    if send(app, &msg) {
        Ok(())
    } else {
        Err("O Lumen não foi aberto pelo launcher.".into())
    }
}

/// Instala no computador (AppImage → pasta pessoal, com atalho no menu) ou
/// troca o instalado por este arquivo, mais novo.
#[tauri::command]
pub async fn launcher_install(app: AppHandle) -> CmdResult<Install> {
    let install = ask(app, ToLauncher::Install).await?;
    // Abrir ao ligar o computador passa a usar o programa instalado.
    crate::autostart::repoint(&install.path);
    Ok(install)
}

/// Depois de instalar: este Lumen fecha e o launcher abre o instalado.
#[tauri::command]
pub fn launcher_switch(app: AppHandle) -> CmdResult<()> {
    tell(&app, ToLauncher::Switch)?;
    crate::quit(&app);
    Ok(())
}

/// "Agora não": não pergunta de novo para este arquivo, e a janela do
/// operador aparece.
#[tauri::command]
pub async fn launcher_decline(app: AppHandle) -> CmdResult<Install> {
    let r = ask(app.clone(), ToLauncher::DeclineInstall).await;
    app.state::<Link>().asking.store(false, Ordering::SeqCst);
    crate::main_window::resume(&app);
    r
}

/// Tira do computador o programa, o atalho e o ícone (os dados ficam).
#[tauri::command]
pub async fn launcher_uninstall(app: AppHandle) -> CmdResult<Install> {
    let install = ask(app, ToLauncher::Uninstall).await?;
    if crate::autostart::enabled() {
        let _ = crate::autostart::set(false);
    }
    Ok(install)
}

/// Procurar atualização agora (a resposta vem pelo evento `launcher`).
#[tauri::command]
pub fn launcher_check(app: AppHandle) -> CmdResult<()> {
    tell(&app, ToLauncher::CheckUpdate)
}

/// A pessoa aceitou: baixar a versão nova (em segundo plano).
#[tauri::command]
pub fn launcher_download(app: AppHandle) -> CmdResult<()> {
    tell(&app, ToLauncher::DownloadUpdate)
}

#[tauri::command]
pub fn launcher_skip(app: AppHandle) -> CmdResult<()> {
    tell(&app, ToLauncher::SkipUpdate)
}

/// Fecha agora e abre já na versão baixada.
#[tauri::command]
pub fn launcher_restart(app: AppHandle) -> CmdResult<()> {
    tell(&app, ToLauncher::ApplyUpdate)?;
    crate::quit(&app);
    Ok(())
}

/// Procurar atualizações sozinho (liga e desliga).
#[tauri::command]
pub fn launcher_auto(app: AppHandle, on: bool) -> CmdResult<()> {
    tell(&app, ToLauncher::AutoUpdate { on })
}
