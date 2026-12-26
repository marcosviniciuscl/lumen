//! Link público do quiz: túnel rápido da Cloudflare (`cloudflared tunnel --url`), grátis e sem
//! conta. O `cloudflared` vai dentro do pacote (`scripts/vendor-cloudflared.sh`).
//!
//! O túnel aponta para a porta só do quiz do servidor (`ServerHandle::quiz_addr`, em
//! 127.0.0.1): pela internet só abre a página do quiz, nunca o controle, a mídia ou o app. O
//! endereço (`https://…trycloudflare.com`) muda a cada vez que liga; o QR dos telões acompanha
//! (evento `quiz_tunnel`, `quiz_url`). A Cloudflare não garante que esse túnel grátis fique no
//! ar: se ele cair, avisa no sino.

use std::io::{BufRead, BufReader};
use std::net::SocketAddr;
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;
use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use crate::notices::{self, Level};
use crate::AppState;

/// Sem endereço em tanto tempo: desiste (sem internet, Cloudflare fora do ar).
const START_TIMEOUT: Duration = Duration::from_secs(40);

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Status {
    /// `off`, `starting`, `on` ou `error`.
    pub state: &'static str,
    /// Endereço da página do quiz pela internet (só com `on`).
    pub url: Option<String>,
    pub error: Option<String>,
}

impl Status {
    fn off() -> Self {
        Self { state: "off", url: None, error: None }
    }
    fn error(msg: &str) -> Self {
        Self { state: "error", url: None, error: Some(msg.into()) }
    }
}

#[derive(Default)]
pub struct Tunnel(Mutex<Inner>);

struct Inner {
    child: Option<Child>,
    status: Status,
    /// Porta do quiz para onde o túnel aponta (o servidor reiniciou: outra porta).
    target: Option<SocketAddr>,
    /// Cada vez que liga ganha um número: a linha de leitura de um túnel velho não mexe no novo.
    run: u64,
}

impl Default for Inner {
    fn default() -> Self {
        Self { child: None, status: Status::off(), target: None, run: 0 }
    }
}

/// O `cloudflared` de dentro do pacote (recursos do Tauri), ou o de `lumen_core::tools`.
fn program(app: &AppHandle) -> std::ffi::OsString {
    let file = if cfg!(windows) { "cloudflared.exe" } else { "cloudflared" };
    app.path()
        .resource_dir()
        .ok()
        .map(|d| d.join(file))
        .filter(|p| p.is_file())
        .map(|p| p.into_os_string())
        .unwrap_or_else(|| lumen_core::tools::program("cloudflared"))
}

/// Endereço `https://…trycloudflare.com` numa linha do registro do `cloudflared`.
fn find_url(line: &str) -> Option<String> {
    let mut rest = line;
    while let Some(i) = rest.find("https://") {
        let tail = &rest[i..];
        let end = tail[8..].find(|c: char| !(c.is_ascii_alphanumeric() || c == '-' || c == '.')).map_or(tail.len(), |e| e + 8);
        // Ponto final da frase não faz parte do endereço.
        let url = tail[..end].trim_end_matches('.');
        if url.ends_with(".trycloudflare.com") && url != "https://api.trycloudflare.com" {
            return Some(url.to_string());
        }
        rest = &tail[8..];
    }
    None
}

fn quiz_addr(app: &AppHandle) -> Option<SocketAddr> {
    app.state::<AppState>().server.lock().ok()?.as_ref().map(|h| h.quiz_addr)
}

pub fn status(app: &AppHandle) -> Status {
    app.try_state::<Tunnel>().and_then(|t| t.0.lock().ok().map(|i| i.status.clone())).unwrap_or_else(Status::off)
}

/// O link público está sendo criado: os telões mostram "Preparando o link…" no lugar do QR
/// (ninguém lê o QR da rede local, que logo vai trocar).
pub fn preparing(app: &AppHandle) -> bool {
    status(app).state == "starting"
}

/// Endereço da página do quiz para o QR: o público, se ligado; senão o da rede local (nenhum
/// enquanto o público está sendo criado).
pub fn quiz_url(app: &AppHandle) -> Option<String> {
    let s = status(app);
    match (s.url, s.state) {
        (Some(url), "on") => return Some(url),
        (_, "starting") => return None,
        _ => {}
    }
    let st = app.state::<AppState>();
    let port = st.server.lock().ok().as_deref().and_then(|s| s.as_ref()).filter(|h| !h.addr.ip().is_loopback()).map(|h| h.addr.port());
    port.and_then(|p| crate::local_ip().map(|ip| format!("http://{ip}:{p}/quiz")))
}

/// Guarda o estado e avisa: servidor (QR das telas pela rede), telões nativos e interface.
fn publish(app: &AppHandle, run: u64, status: Status) {
    let Some(t) = app.try_state::<Tunnel>() else { return };
    {
        let Ok(mut i) = t.0.lock() else { return };
        if i.run != run || i.status == status {
            return;
        }
        i.status = status.clone();
    }
    let url = (status.state == "on").then(|| status.url.clone()).flatten();
    if let Some(h) = app.state::<AppState>().server.lock().ok().as_deref().and_then(|s| s.as_ref()) {
        h.set_quiz_public_url(url);
        h.set_quiz_preparing(status.state == "starting");
    }
    crate::native::refresh(app);
    let _ = app.emit("quiz_tunnel", &status);
}

/// Liga o túnel (já ligado: devolve como está). O endereço chega depois, pelo evento.
pub fn start(app: &AppHandle) -> Result<Status, String> {
    let Some(target) = quiz_addr(app) else { return Err("O servidor do Lumen não está ligado.".into()) };
    let t = app.state::<Tunnel>();
    let run = {
        let mut i = t.0.lock().map_err(|e| e.to_string())?;
        if i.child.is_some() && matches!(i.status.state, "starting" | "on") {
            return Ok(i.status.clone());
        }
        i.run += 1;
        i.target = Some(target);
        i.run
    };
    publish(app, run, Status { state: "starting", url: None, error: None });
    let app2 = app.clone();
    // A linha que abre o cloudflared é a mesma que lê o registro dele e vive enquanto ele vive:
    // no Linux ele morre junto com ela (PR_SET_PDEATHSIG), até se o Lumen cair.
    std::thread::Builder::new()
        .name("tunel".into())
        .spawn(move || run_tunnel(&app2, run, target))
        .map_err(|e| e.to_string())?;
    // Sem endereço depois de um tempo: desiste.
    let app3 = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(START_TIMEOUT);
        if status(&app3).state == "starting" && current(&app3, run) {
            let Some(run) = bump(&app3) else { return };
            kill(&app3);
            fail(&app3, run, NO_NET);
        }
    });
    Ok(status(app))
}

const NO_NET: &str = "Não deu para criar o link público. Confira a internet deste computador.";

/// Não ligou: o QR volta ao da rede local e o sino avisa (no começo do quiz ninguém está
/// olhando o botão).
fn fail(app: &AppHandle, run: u64, msg: &str) {
    publish(app, run, Status::error(msg));
    let body = format!("{msg} O QR do telão é o da rede local: só entra quem está no mesmo Wi-Fi deste computador.");
    notices::add(app, Level::Warn, "quiz", "Não deu para criar o link público do quiz", &body, true);
}

/// Novo número: a linha de leitura do túnel que vai fechar não mexe mais no estado.
fn bump(app: &AppHandle) -> Option<u64> {
    let t = app.try_state::<Tunnel>()?;
    let mut i = t.0.lock().ok()?;
    i.run += 1;
    Some(i.run)
}

fn current(app: &AppHandle, run: u64) -> bool {
    app.try_state::<Tunnel>().and_then(|t| t.0.lock().ok().map(|i| i.run == run)).unwrap_or(false)
}

fn run_tunnel(app: &AppHandle, run: u64, target: SocketAddr) {
    let mut cmd = Command::new(program(app));
    cmd.args(["tunnel", "--no-autoupdate", "--url", &format!("http://{target}")]);
    cmd.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::piped());
    #[cfg(target_os = "linux")]
    unsafe {
        use std::os::unix::process::CommandExt;
        cmd.pre_exec(|| {
            libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM);
            Ok(())
        });
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // sem janela de console
    }
    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            tracing::warn!("link público: o cloudflared não abriu: {e}");
            let msg = if e.kind() == std::io::ErrorKind::NotFound { "O programa do link público (cloudflared) não veio junto." } else { "O programa do link público não abriu." };
            fail(app, run, msg);
            return;
        }
    };
    let err = child.stderr.take();
    {
        let t = app.state::<Tunnel>();
        let Ok(mut i) = t.0.lock() else { return };
        if i.run != run {
            // Desligaram enquanto abria.
            let _ = child.kill();
            let _ = child.wait();
            return;
        }
        i.child = Some(child);
    }
    tracing::info!("link público: túnel para {target}");
    let mut url: Option<String> = None;
    let mut on = false;
    if let Some(err) = err {
        for line in BufReader::new(err).lines().map_while(Result::ok) {
            tracing::debug!(target: "lumen::rede", "cloudflared: {line}");
            if url.is_none() {
                url = find_url(&line);
            }
            // O endereço sai antes de a ligação ficar pronta: espera ela registrar.
            if !on && line.contains("Registered tunnel connection") {
                if let Some(u) = &url {
                    on = true;
                    let page = format!("{u}/quiz");
                    tracing::info!("link público ligado: {page}");
                    publish(app, run, Status { state: "on", url: Some(page.clone()), error: None });
                    notices::add(app, Level::Ok, "quiz", "Link público do quiz ligado", &page, false);
                }
            }
        }
    }
    // O cloudflared fechou: desligado à mão, ou caiu.
    if current(app, run) {
        if let Some(mut c) = app.state::<Tunnel>().0.lock().ok().and_then(|mut i| i.child.take()) {
            let _ = c.wait();
        }
        if status(app).state != "off" {
            tracing::warn!("link público: o cloudflared fechou");
            if !on {
                fail(app, run, NO_NET);
            } else {
                publish(app, run, Status::error("O link público caiu. Crie de novo (o endereço muda)."));
                notices::add(app, Level::Warn, "quiz", "O link público do quiz caiu", "Crie de novo na tela Interativos: o endereço e o QR mudam.", true);
            }
        }
    }
}

/// Fecha o cloudflared, se estiver aberto.
fn kill(app: &AppHandle) {
    if let Some(mut c) = app.try_state::<Tunnel>().and_then(|t| t.0.lock().ok().and_then(|mut i| i.child.take())) {
        let _ = c.kill();
        let _ = c.wait();
    }
}

pub fn stop(app: &AppHandle) -> Status {
    let Some(run) = bump(app) else { return Status::off() };
    kill(app);
    publish(app, run, Status::off());
    status(app)
}

/// O servidor reiniciou (porta do quiz nova): o túnel ligado é refeito (o endereço muda).
pub fn server_changed(app: &AppHandle) {
    let (on, target) = {
        let Some(t) = app.try_state::<Tunnel>() else { return };
        let Ok(i) = t.0.lock() else { return };
        (matches!(i.status.state, "starting" | "on"), i.target)
    };
    if on && target != quiz_addr(app) {
        stop(app);
        if let Err(e) = start(app) {
            tracing::warn!("link público: {e}");
        }
    }
}

#[tauri::command]
pub fn quiz_tunnel(app: AppHandle, on: bool) -> crate::CmdResult<Status> {
    if on {
        start(&app)
    } else {
        Ok(stop(&app))
    }
}

#[tauri::command]
pub fn quiz_tunnel_status(app: AppHandle) -> Status {
    status(&app)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_quick_tunnel_address() {
        let box_line = "2026-12-26T10:00:00Z INF |  https://calm-river-words-here.trycloudflare.com                              |";
        assert_eq!(find_url(box_line).as_deref(), Some("https://calm-river-words-here.trycloudflare.com"));
        let api = r#"ERR failed to request quick Tunnel: Post "https://api.trycloudflare.com/tunnel": dial tcp"#;
        assert_eq!(find_url(api), None);
        assert_eq!(find_url("INF Requesting new quick Tunnel on trycloudflare.com..."), None);
        assert_eq!(find_url("veja https://exemplo.com e https://a-b.trycloudflare.com."), Some("https://a-b.trycloudflare.com".into()));
    }
}
