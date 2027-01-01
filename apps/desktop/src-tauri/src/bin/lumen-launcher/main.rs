//! Launcher do Lumen: o programa que o atalho abre de fato. O `lumen-desktop`
//! passa a vez para ele (`launch::hand_off`); ele abre o Lumen e fica de olho:
//!
//! - o Lumen fechou com erro, foi derrubado pelo sistema ou ficou 1 minuto sem
//!   responder: grava um relatório, deixa um recado na central de notificações
//!   e abre de novo, com os telões que estavam abertos;
//! - 3 quedas em 5 minutos: para e pergunta (não fica reabrindo sem fim);
//! - instalação do AppImage na pasta pessoal (`install.rs`): pergunta na
//!   janelinha de abertura, troca pelo arquivo mais novo, abre o instalado;
//! - atualização automática com volta atrás (`update.rs`).
//!
//! É pequeno de propósito: só usa o `launch.rs`, que o Lumen também usa.
#![cfg_attr(windows, windows_subsystem = "windows")]

#[path = "../../launch.rs"]
mod launch;
mod install;
mod update;

use std::ffi::OsString;
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use install::{Installer, Start};
use launch::{FromLauncher, InboxItem, Level, ToLauncher};
use update::Updater;

/// Sem sinal de vida por esse tempo, com a tela já aberta: travou.
const HANG: Duration = Duration::from_secs(60);
/// Tantas quedas em tanto tempo: para de reabrir e pergunta.
const MAX_CRASHES: usize = 3;
const CRASH_WINDOW: Duration = Duration::from_secs(5 * 60);
/// Código de saída quando a versão nova (em teste) não abriu: o launcher da
/// versão de antes, que está de olho, volta para ela.
const TRIAL_FAILED: i32 = 3;

pub(crate) fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// O que as linhas do launcher dividem.
pub(crate) struct Ctx {
    pub installer: Installer,
    pub updater: Updater,
    pub watch: Mutex<Watch>,
    /// A conexão com o Lumen aberto agora (para mandar avisos a qualquer hora).
    out: Mutex<Option<TcpStream>>,
    /// Esta é a versão que acabou de entrar e ainda não abriu a tela.
    pub trial: bool,
}

impl Ctx {
    pub fn new(installer: Installer, updater: Updater, trial: bool) -> Self {
        Self { installer, updater, watch: Mutex::new(Watch::default()), out: Mutex::new(None), trial }
    }

    /// Manda ao Lumen, se ele estiver conectado.
    pub fn push(&self, msg: &FromLauncher) {
        let mut out = lock(&self.out);
        if let Some(s) = out.as_mut() {
            if send(s, msg).is_err() {
                *out = None;
            }
        }
    }
}

fn main() {
    let Ok(me) = std::env::current_exe() else { return };
    let app = me.with_file_name(if cfg!(windows) { "lumen-desktop.exe" } else { "lumen-desktop" });
    let args: Vec<OsString> = std::env::args_os().skip(1).collect();
    #[cfg(windows)]
    if let [flag, dir] = args.as_slice() {
        if flag == update::OUTSIDE {
            return update::from_outside(Path::new(dir));
        }
    }
    let installer = Installer::from_env();
    installer.heal();
    // Outro launcher aberto (Lumen aberto duas vezes): só ele mexe no programa.
    let mut guard = installer.data.as_deref().and_then(install::take_lock);
    if guard.is_some() {
        if let Start::OpenInstalled(note) = installer.startup() {
            installer.note(note);
            drop(guard.take());
            if let Some(Ok(_)) = installer.program().map(|p| install::spawn(&p)) {
                return;
            }
            guard = installer.data.as_deref().and_then(install::take_lock);
        }
        // A pessoa aceitou a atualização e ela já baixou: entra agora.
        if installer.is_installed_copy() && installer.load_prefs().staged.is_some() {
            match update::enter(&installer, &mut guard) {
                Ok(()) => return,
                Err(e) => eprintln!("launcher: a atualização não entrou ({e})"),
            }
        }
    }
    let prefs = installer.load_prefs();
    let trial = installer.is_installed_copy() && prefs.pending.as_ref().is_some_and(|p| p.to == installer.version);
    if installer.is_installed_copy() && !trial && prefs.pending.is_some() {
        let _ = installer.edit(|p| p.pending = None);
    }
    let updater = Updater::new(&installer);
    let ctx = Arc::new(Ctx::new(installer, updater, trial));
    let listener = match TcpListener::bind("127.0.0.1:0") {
        Ok(l) => l,
        Err(e) => {
            // Sem o canal não dá para vigiar: abre o Lumen sozinho.
            eprintln!("launcher: sem canal local ({e}); abrindo o Lumen sem vigiar");
            let _ = Command::new(&app).args(&args).env(launch::ENV_SKIP, "1").status();
            return;
        }
    };
    let Ok(addr) = listener.local_addr() else { return };
    let token = uuid::Uuid::new_v4().simple().to_string();
    {
        let (token, ctx) = (token.clone(), ctx.clone());
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let (token, ctx) = (token.clone(), ctx.clone());
                std::thread::spawn(move || serve(stream, &token, &ctx));
            }
        });
    }
    if guard.is_some() && ctx.updater.enabled() {
        let ctx = ctx.clone();
        std::thread::spawn(move || update::auto_loop(ctx));
    }
    let sup = Supervisor {
        app,
        args,
        channel: format!("{addr} {token}"),
        data: launch::data_dir(),
        logs: launch::log_dir(),
        ask: Box::new(ask_retry),
        trial,
    };
    if sup.run(&ctx.watch) {
        std::process::exit(TRIAL_FAILED);
    }
    let (switch, apply) = {
        let w = lock(&ctx.watch);
        (w.switch, w.apply)
    };
    let inst = &ctx.installer;
    if switch {
        // Instalou pelo arquivo baixado: abre o instalado (de olho, se trocou
        // uma versão por outra).
        match inst.load_prefs().pending.filter(|p| p.to == inst.version) {
            Some(p) => update::finish(inst, guard, &p),
            None => {
                drop(guard);
                if let Some(p) = inst.program() {
                    let _ = install::spawn(&p);
                }
            }
        }
    } else if apply {
        match update::enter(inst, &mut guard) {
            Ok(()) => {}
            Err(e) => {
                inst.note(InboxItem::new(Level::Error, "update", "A atualização não entrou", &e, true));
                drop(guard);
                if let Some(p) = inst.program() {
                    let _ = install::spawn(&p);
                }
            }
        }
    }
}

// ---------------------------------------------------------------- vigia

/// O que o Lumen aberto agora contou pelo canal.
#[derive(Default)]
struct Watch {
    /// A tela do operador abriu.
    ready: bool,
    /// O operador mandou sair.
    leaving: bool,
    last_alive: Option<Instant>,
    /// Telões abertos no último sinal de vida.
    screens: Vec<String>,
    /// Ao fechar: abrir o programa instalado (acabou de instalar).
    switch: bool,
    /// Ao fechar: pôr a versão baixada no lugar e abri-la.
    apply: bool,
}

impl Watch {
    fn hung(&self, now: Instant) -> bool {
        self.ready && !self.leaving && self.last_alive.is_some_and(|t| now.duration_since(t) > HANG)
    }
}

#[derive(Debug)]
enum End {
    Exited(ExitStatus),
    Hung,
    Lost(String),
}

struct Supervisor {
    app: PathBuf,
    args: Vec<OsString>,
    /// `LUMEN_LAUNCHER` para o Lumen: endereço e senha do canal.
    channel: String,
    /// Pasta de dados (recados para a central de notificações).
    data: Option<PathBuf>,
    /// Pasta de registro (lumen.log e os relatórios).
    logs: Option<PathBuf>,
    /// Pergunta se tenta de novo depois de muitas quedas.
    ask: Box<dyn Fn(&str) -> bool>,
    /// Versão nova em teste: caiu antes de abrir a tela, não reabre (o
    /// launcher da versão de antes volta para ela).
    trial: bool,
}

impl Supervisor {
    /// Abre e reabre o Lumen. `true`: a versão em teste não abriu.
    fn run(&self, watch: &Mutex<Watch>) -> bool {
        let mut crashes: Vec<Instant> = Vec::new();
        let mut reopen: Vec<String> = Vec::new();
        // Quando caiu (ms): a próxima abertura volta o que estava no ar.
        let mut recover: Option<u64> = None;
        loop {
            *lock(watch) = Watch::default();
            let mut cmd = Command::new(&self.app);
            cmd.args(&self.args).env(launch::ENV, &self.channel);
            if !reopen.is_empty() {
                cmd.env("LUMEN_OPEN_SCREENS", reopen.join(","));
            }
            if let Some(ms) = recover {
                cmd.env(launch::ENV_RECOVER, ms.to_string());
            }
            let started = Instant::now();
            let mut child = match install::retry_busy(|| cmd.spawn()) {
                Ok(c) => c,
                Err(e) => {
                    let msg = format!("O Lumen não abriu: {e}");
                    self.note(Level::Error, "crash", "O Lumen não abriu", &msg);
                    if self.trial {
                        return true;
                    }
                    (self.ask)(&msg);
                    return false;
                }
            };
            let end = wait(&mut child, watch);
            let (ready, leaving, screens, last_alive) = {
                let w = lock(watch);
                (w.ready, w.leaving, w.screens.clone(), w.last_alive)
            };
            match &end {
                End::Exited(st) if st.success() || leaving => return false,
                End::Lost(_) => return false,
                _ if leaving => return false,
                _ => {}
            }
            let reason = describe(&end);
            if self.trial && !ready {
                // Quem conta é o launcher da versão de antes, ao voltar.
                return true;
            }
            let report = self.report(&reason, ready, started.elapsed());
            let when = chrono::Local::now().format("%H:%M");
            let mut body = format!("Às {when}: {reason}.");
            if let Some(r) = &report {
                body.push_str(&format!(" O relatório está em {}.", r.display()));
            }
            crashes.retain(|t| t.elapsed() < CRASH_WINDOW);
            crashes.push(Instant::now());
            if crashes.len() >= MAX_CRASHES {
                self.note(Level::Error, "crash", "O Lumen fechou várias vezes seguidas", &body);
                let ask = format!(
                    "O Lumen fechou {MAX_CRASHES} vezes em poucos minutos.\n\nÚltimo motivo: {reason}.\n\nQuer tentar abrir de novo?"
                );
                if !(self.ask)(&ask) {
                    return false;
                }
                crashes.clear();
            } else {
                let title = match end {
                    End::Hung => "O Lumen parou de responder e foi reaberto",
                    _ if ready => "O Lumen fechou sozinho e foi reaberto",
                    _ => "O Lumen não conseguiu abrir e foi aberto de novo",
                };
                self.note(Level::Warn, "crash", title, &body);
            }
            if !screens.is_empty() {
                reopen = screens;
            }
            // Travou: caiu quando parou de dar sinal de vida, não agora.
            let quiet = match end {
                End::Hung => last_alive.map(|t| t.elapsed().as_millis() as u64).unwrap_or(0),
                _ => 0,
            };
            recover = Some(launch::now_ms().saturating_sub(quiet));
            std::thread::sleep(Duration::from_millis(300));
        }
    }

    /// Recado para a central de notificações (o Lumen lê ao abrir).
    fn note(&self, level: Level, kind: &str, title: &str, body: &str) {
        let Some(data) = &self.data else { return };
        let _ = launch::push_inbox(data, &InboxItem::new(level, kind, title, body, false));
    }

    /// Grava o relatório da queda, com o fim do `lumen.log`.
    fn report(&self, reason: &str, ready: bool, uptime: Duration) -> Option<PathBuf> {
        let logs = self.logs.as_ref()?;
        let dir = logs.join("relatorios");
        fs::create_dir_all(&dir).ok()?;
        let now = chrono::Local::now();
        let file = dir.join(format!("lumen-queda-{}.txt", now.format("%Y%m%d-%H%M%S")));
        let text = format!(
            "Relatório de queda do Lumen\n\nQuando: {}\nVersão: {}\nSistema: {} {}\nO que houve: {reason}\n\
             A tela já tinha aberto: {}\nTempo aberto: {} s\n\nÚltimas linhas do registro (lumen.log):\n\n{}\n",
            now.format("%d/%m/%Y %H:%M:%S"),
            env!("CARGO_PKG_VERSION"),
            std::env::consts::OS,
            std::env::consts::ARCH,
            if ready { "sim" } else { "não" },
            uptime.as_secs(),
            tail(&logs.join("lumen.log"), 300),
        );
        fs::write(&file, text).ok()?;
        Some(file)
    }
}

/// Espera o Lumen fechar, ou travar.
fn wait(child: &mut std::process::Child, watch: &Mutex<Watch>) -> End {
    let mut last_tick = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(st)) => return End::Exited(st),
            Ok(None) => {}
            Err(e) => return End::Lost(e.to_string()),
        }
        std::thread::sleep(Duration::from_millis(500));
        let now = Instant::now();
        // O computador dormiu (o próprio launcher ficou parado): não é trava.
        let slept = now.duration_since(last_tick) > Duration::from_secs(10);
        last_tick = now;
        let mut w = lock(watch);
        if slept {
            if w.last_alive.is_some() {
                w.last_alive = Some(now);
            }
            continue;
        }
        if w.hung(now) {
            drop(w);
            let _ = child.kill();
            let _ = child.wait();
            return End::Hung;
        }
    }
}

fn describe(end: &End) -> String {
    match end {
        End::Hung => format!("ficou {} segundos sem responder", HANG.as_secs()),
        End::Lost(e) => format!("o launcher perdeu o Lumen de vista ({e})"),
        End::Exited(st) => exit_reason(st),
    }
}

#[cfg(unix)]
fn exit_reason(st: &ExitStatus) -> String {
    use std::os::unix::process::ExitStatusExt;
    if let Some(sig) = st.signal() {
        let what = match sig {
            4 => "instrução inválida",
            6 => "o programa abortou",
            7 | 11 => "falha de memória",
            8 => "erro de conta",
            9 => "foi encerrado à força (pode ter sido falta de memória)",
            15 => "pediram para ele fechar",
            _ => "foi encerrado pelo sistema",
        };
        return format!("{what} (sinal {sig})");
    }
    match st.code() {
        Some(101) => "o programa travou com um erro interno (código 101)".into(),
        Some(c) => format!("fechou com erro (código {c})"),
        None => "fechou sem dizer o motivo".into(),
    }
}

#[cfg(not(unix))]
fn exit_reason(st: &ExitStatus) -> String {
    let code = st.code().unwrap_or(-1) as u32;
    let what = match code {
        101 => return "o programa travou com um erro interno (código 101)".into(),
        0xc000_0005 => "falha de memória",
        0xc000_001d => "instrução inválida",
        0xc000_00fd => "acabou a memória de trabalho",
        0xc000_0409 => "o programa abortou",
        0xc000_0135 | 0xc000_0139 => "faltou um arquivo do programa",
        0xc000_0017 => "faltou memória",
        _ => "fechou com erro",
    };
    format!("{what} (código {code:#x})")
}

/// As últimas `n` linhas de um arquivo de texto.
fn tail(path: &Path, n: usize) -> String {
    let Ok(bytes) = fs::read(path) else { return "(sem registro)".into() };
    let text = String::from_utf8_lossy(&bytes);
    let lines: Vec<&str> = text.lines().collect();
    lines[lines.len().saturating_sub(n)..].join("\n")
}

/// Depois de muitas quedas: caixa de mensagem do sistema.
#[cfg(target_os = "linux")]
fn ask_retry(text: &str) -> bool {
    use gtk::prelude::*;
    if gtk::init().is_err() {
        return false;
    }
    let d = gtk::MessageDialog::new(None::<&gtk::Window>, gtk::DialogFlags::MODAL, gtk::MessageType::Warning, gtk::ButtonsType::None, text);
    d.set_title("Lumen");
    d.add_button("Fechar", gtk::ResponseType::Close);
    d.add_button("Abrir de novo", gtk::ResponseType::Accept);
    d.set_default_response(gtk::ResponseType::Accept);
    let answer = d.run();
    d.hide();
    while gtk::events_pending() {
        gtk::main_iteration();
    }
    answer == gtk::ResponseType::Accept
}

#[cfg(windows)]
fn ask_retry(text: &str) -> bool {
    use windows::core::{w, HSTRING};
    use windows::Win32::UI::WindowsAndMessaging::{MessageBoxW, IDYES, MB_ICONWARNING, MB_SETFOREGROUND, MB_YESNO};
    // SAFETY: caixa de mensagem comum, com textos que vivem até ela fechar.
    unsafe { MessageBoxW(None, &HSTRING::from(text), w!("Lumen"), MB_YESNO | MB_ICONWARNING | MB_SETFOREGROUND) == IDYES }
}

#[cfg(not(any(target_os = "linux", windows)))]
fn ask_retry(_text: &str) -> bool {
    false
}

// ---------------------------------------------------------------- canal

fn send(out: &mut TcpStream, msg: &FromLauncher) -> std::io::Result<()> {
    let line = serde_json::to_string(msg).map_err(std::io::Error::other)?;
    writeln!(out, "{line}")
}

/// Uma conexão do Lumen: a primeira linha tem que trazer a senha.
fn serve(stream: TcpStream, token: &str, ctx: &Arc<Ctx>) {
    let Ok(mut out) = stream.try_clone() else { return };
    let mut lines = BufReader::new(stream).lines();
    match lines.next().and_then(Result::ok).and_then(|l| serde_json::from_str::<ToLauncher>(&l).ok()) {
        Some(ToLauncher::Hello { token: t, .. }) if t == token => {}
        _ => return,
    }
    if send(&mut out, &FromLauncher::Welcome { install: ctx.installer.info(), update: ctx.updater.snapshot() }).is_err() {
        return;
    }
    *lock(&ctx.out) = out.try_clone().ok();
    for line in lines {
        let Ok(line) = line else { break };
        let Ok(msg) = serde_json::from_str::<ToLauncher>(&line) else { continue };
        let done = match msg {
            ToLauncher::Ready => {
                lock(&ctx.watch).ready = true;
                update::confirm(ctx);
                None
            }
            ToLauncher::Alive { screens } => {
                let mut w = lock(&ctx.watch);
                w.last_alive = Some(Instant::now());
                w.screens = screens;
                None
            }
            ToLauncher::Bye => {
                lock(&ctx.watch).leaving = true;
                None
            }
            ToLauncher::Switch => {
                let mut w = lock(&ctx.watch);
                w.switch = true;
                w.leaving = true;
                None
            }
            ToLauncher::ApplyUpdate => {
                let mut w = lock(&ctx.watch);
                w.apply = true;
                w.leaving = true;
                None
            }
            ToLauncher::CheckUpdate => {
                let ctx = ctx.clone();
                std::thread::spawn(move || update::check(&ctx, true));
                None
            }
            ToLauncher::DownloadUpdate => {
                update::download(ctx);
                None
            }
            ToLauncher::SkipUpdate => {
                update::skip(ctx);
                None
            }
            ToLauncher::AutoUpdate { on } => {
                update::set_auto(ctx, on);
                None
            }
            ToLauncher::Install => Some(ctx.installer.install()),
            ToLauncher::DeclineInstall => Some(ctx.installer.decline()),
            ToLauncher::Uninstall => Some(ctx.installer.uninstall()),
            ToLauncher::Hello { .. } => None,
        };
        if let Some(r) = done {
            let msg = match r {
                Ok(install) => FromLauncher::Done { ok: true, message: String::new(), install },
                Err(message) => FromLauncher::Done { ok: false, message, install: ctx.installer.info() },
            };
            // Pela conexão guardada: avisos de outras linhas não se misturam.
            ctx.push(&msg);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hang_needs_the_screen_open_and_a_long_silence() {
        let now = Instant::now();
        let old = now - HANG - Duration::from_secs(1);
        let w = |ready, leaving, last| Watch { ready, leaving, last_alive: last, ..Default::default() };
        assert!(w(true, false, Some(old)).hung(now));
        assert!(!w(false, false, Some(old)).hung(now), "ainda abrindo");
        assert!(!w(true, true, Some(old)).hung(now), "saindo");
        assert!(!w(true, false, None).hung(now), "sem sinal nenhum ainda");
        assert!(!w(true, false, Some(now)).hung(now));
    }

    #[cfg(unix)]
    #[test]
    fn explains_how_it_closed() {
        use std::os::unix::process::ExitStatusExt;
        assert_eq!(exit_reason(&ExitStatus::from_raw(11)), "falha de memória (sinal 11)");
        assert_eq!(exit_reason(&ExitStatus::from_raw(101 << 8)), "o programa travou com um erro interno (código 101)");
        assert_eq!(exit_reason(&ExitStatus::from_raw(3 << 8)), "fechou com erro (código 3)");
    }

    /// Um "Lumen" de mentira: um script que fecha com o código da vez.
    #[cfg(unix)]
    fn fake_app(dir: &Path, codes: &[i32]) -> PathBuf {
        let list = codes.iter().map(|c| c.to_string()).collect::<Vec<_>>().join(" ");
        let script = format!(
            "#!/bin/sh\nn=$(cat \"{d}/n\" 2>/dev/null || echo 0)\necho $((n+1)) > \"{d}/n\"\necho \"$LUMEN_OPEN_SCREENS\" >> \"{d}/telas\"\n\
             set -- {list}\nshift $n\nexit ${{1:-0}}\n",
            d = dir.display()
        );
        let f = dir.join("lumen-desktop");
        fs::write(&f, script).unwrap();
        install::make_executable(&f).unwrap();
        f
    }

    #[cfg(unix)]
    fn supervisor(dir: &Path, app: PathBuf, asked: Arc<Mutex<u32>>) -> Supervisor {
        Supervisor {
            app,
            args: vec![],
            channel: "127.0.0.1:1 x".into(),
            data: Some(dir.join("data")),
            logs: Some(dir.join("logs")),
            ask: Box::new(move |_| {
                *asked.lock().unwrap() += 1;
                false
            }),
            trial: false,
        }
    }

    #[cfg(unix)]
    #[test]
    fn reopens_after_a_crash_and_stops_when_it_closes_normally() {
        let dir = tempfile::tempdir().unwrap();
        let app = fake_app(dir.path(), &[3, 0]);
        let asked = Arc::new(Mutex::new(0));
        supervisor(dir.path(), app, asked.clone()).run(&Mutex::new(Watch::default()));
        assert_eq!(fs::read_to_string(dir.path().join("n")).unwrap().trim(), "2");
        assert_eq!(*asked.lock().unwrap(), 0);
        let inbox = launch::take_inbox(&dir.path().join("data"));
        assert_eq!(inbox.len(), 1);
        assert_eq!((inbox[0].level, inbox[0].kind.as_str()), (Level::Warn, "crash"));
        assert!(inbox[0].body.contains("código 3"), "{}", inbox[0].body);
        let reports: Vec<_> = fs::read_dir(dir.path().join("logs/relatorios")).unwrap().collect();
        assert_eq!(reports.len(), 1);
    }

    #[cfg(unix)]
    #[test]
    fn new_version_in_test_does_not_reopen_after_a_crash() {
        let dir = tempfile::tempdir().unwrap();
        let app = fake_app(dir.path(), &[1, 0]);
        let asked = Arc::new(Mutex::new(0));
        let sup = Supervisor { trial: true, ..supervisor(dir.path(), app, asked.clone()) };
        assert!(sup.run(&Mutex::new(Watch::default())), "conta que falhou");
        assert_eq!(fs::read_to_string(dir.path().join("n")).unwrap().trim(), "1", "não reabre: a versão de antes volta");
        assert_eq!(*asked.lock().unwrap(), 0);
    }

    #[cfg(unix)]
    #[test]
    fn three_crashes_in_a_row_stop_and_ask() {
        let dir = tempfile::tempdir().unwrap();
        let app = fake_app(dir.path(), &[1, 1, 1, 1, 1]);
        let asked = Arc::new(Mutex::new(0));
        supervisor(dir.path(), app, asked.clone()).run(&Mutex::new(Watch::default()));
        assert_eq!(fs::read_to_string(dir.path().join("n")).unwrap().trim(), "3", "não reabre sem fim");
        assert_eq!(*asked.lock().unwrap(), 1);
        let inbox = launch::take_inbox(&dir.path().join("data"));
        assert_eq!(inbox.iter().map(|m| m.level).collect::<Vec<_>>(), vec![Level::Warn, Level::Warn, Level::Error]);
    }
}
