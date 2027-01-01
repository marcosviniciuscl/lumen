//! O que o Lumen e o launcher (`src/bin/lumen-launcher.rs`) dividem: o canal
//! local entre os dois, as pastas e a caixa de recados.
//!
//! - O launcher abre o Lumen com `LUMEN_LAUNCHER=127.0.0.1:porta senha`; o
//!   Lumen conecta e manda uma linha JSON por mensagem (`ToLauncher`).
//! - Recados para a central de notificações, quando o Lumen não está aberto
//!   (caiu e vai ser reaberto, a atualização voltou atrás), vão para
//!   `avisos-do-launcher.jsonl` na pasta de dados; o Lumen os lê ao abrir. Com
//!   o Lumen aberto, vão pelo canal (`FromLauncher::Notice`).
#![allow(dead_code)]

use std::io::Write;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// Endereço do canal e a senha, dados pelo launcher ao Lumen.
pub const ENV: &str = "LUMEN_LAUNCHER";
/// Com esta variável, o Lumen abre sem o launcher.
pub const ENV_SKIP: &str = "LUMEN_NO_LAUNCHER";
/// No desenvolvimento (compilação de depuração) o launcher só entra com esta.
pub const ENV_DEV: &str = "LUMEN_LAUNCHER_DEV";
/// O launcher reabriu o Lumen depois de uma queda: quando caiu (ms desde 1970). O Lumen volta o
/// que estava no ar (`Engine::recover`); sem ela, abre limpo.
pub const ENV_RECOVER: &str = "LUMEN_RECOVER";
/// O mesmo `identifier` do `tauri.conf.json` (nome da pasta de dados).
pub const IDENT: &str = "app.lumen.desktop";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Level {
    Info,
    Ok,
    Warn,
    Error,
}

/// Recado para a central de notificações.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct InboxItem {
    pub at_ms: u64,
    pub level: Level,
    /// Assunto (ícone na interface): `launcher`, `crash`, `update`…
    pub kind: String,
    pub title: String,
    #[serde(default)]
    pub body: String,
    /// Também mostra o balão (quando a tela do operador aparecer).
    #[serde(default)]
    pub toast: bool,
}

impl InboxItem {
    pub fn new(level: Level, kind: &str, title: &str, body: &str, toast: bool) -> Self {
        Self { at_ms: now_ms(), level, kind: kind.into(), title: title.into(), body: body.into(), toast }
    }
}

/// Lumen → launcher.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ToLauncher {
    Hello { token: String, version: String },
    /// A tela do operador carregou: abriu de verdade.
    Ready,
    /// Sinal de vida (a cada poucos segundos), com os telões abertos agora.
    Alive { screens: Vec<String> },
    /// O operador mandou sair: a próxima saída não é queda.
    Bye,
    /// Instalar (ou trocar o instalado por) este AppImage.
    Install,
    DeclineInstall,
    Uninstall,
    /// Depois de instalar pelo arquivo baixado: este Lumen fecha e o launcher
    /// abre o programa instalado.
    Switch,
    /// Procurar atualização agora (a pessoa apertou o botão).
    CheckUpdate,
    /// A pessoa aceitou: baixar a versão nova.
    DownloadUpdate,
    /// Não oferecer de novo esta versão.
    SkipUpdate,
    /// Fechar agora e abrir já na versão baixada.
    ApplyUpdate,
    /// Procurar atualizações sozinho (liga e desliga).
    AutoUpdate { on: bool },
}

/// Launcher → Lumen.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum FromLauncher {
    Welcome {
        install: Install,
        #[serde(default)]
        update: Update,
    },
    /// Resposta a `Install`, `DeclineInstall` e `Uninstall`.
    Done { ok: bool, message: String, install: Install },
    /// Mudou algo na atualização (procurando, achou, baixando, pronta…).
    Update { update: Update },
    /// Notificação para a central, na hora.
    Notice { item: InboxItem },
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InstallState {
    /// Não se instala assim (desenvolvimento, Windows, .deb).
    #[default]
    None,
    /// Rodando de um AppImage solto: oferecer instalar.
    Offer,
    /// AppImage solto mais novo que o instalado: oferecer atualizar.
    Upgrade,
    /// A pessoa disse "Agora não" para este arquivo.
    Declined,
    Installed,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Install {
    pub state: InstallState,
    /// Onde o programa fica (ou ficaria) instalado.
    pub path: String,
    /// Versão do programa instalado ("" se não se sabe ou não há).
    #[serde(default)]
    pub installed: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UpdateState {
    /// Não se atualiza por aqui (AppImage solto, .deb, Windows, sem chave).
    #[default]
    Off,
    Idle,
    Checking,
    /// Já é a versão mais nova.
    Latest,
    Available,
    Downloading,
    /// Baixada e conferida: entra ao abrir de novo.
    Ready,
    Failed,
}

/// A atualização automática, como o launcher vê agora.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Update {
    pub state: UpdateState,
    /// A versão nova.
    #[serde(default)]
    pub version: String,
    /// O que mudou.
    #[serde(default)]
    pub notes: String,
    /// Tamanho do arquivo e quanto já baixou (bytes).
    #[serde(default)]
    pub size: u64,
    #[serde(default)]
    pub done: u64,
    /// O erro, em `Failed`.
    #[serde(default)]
    pub message: String,
    /// Procura sozinho (ao abrir e a cada poucas horas).
    #[serde(default)]
    pub auto: bool,
    /// Quando procurou pela última vez (ms).
    #[serde(default)]
    pub checked_ms: u64,
}

/// `a` é mais nova que `b`? Compara os números ("0.10.0" > "0.9.3"); com os
/// números iguais, a sem sufixo ("1.0.0") vence a de teste ("1.0.0-beta").
pub fn newer(a: &str, b: &str) -> bool {
    fn parts(v: &str) -> (Vec<u64>, bool) {
        let v = v.trim().trim_start_matches('v');
        let (nums, pre) = match v.split_once('-') {
            Some((n, _)) => (n, true),
            None => (v, false),
        };
        (nums.split('.').map(|p| p.parse().unwrap_or(0)).collect(), pre)
    }
    let ((mut x, xp), (mut y, yp)) = (parts(a), parts(b));
    let n = x.len().max(y.len());
    x.resize(n, 0);
    y.resize(n, 0);
    match x.cmp(&y) {
        std::cmp::Ordering::Equal => !xp && yp,
        o => o == std::cmp::Ordering::Greater,
    }
}

pub fn now_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

fn env_dir(var: &str) -> Option<PathBuf> {
    std::env::var_os(var).map(PathBuf::from).filter(|p| p.is_absolute())
}

/// Dados do usuário: `~/.local/share` no Linux, `%APPDATA%` no Windows.
pub fn user_data() -> Option<PathBuf> {
    if cfg!(windows) {
        env_dir("APPDATA")
    } else {
        env_dir("XDG_DATA_HOME").or_else(|| env_dir("HOME").map(|h| h.join(".local").join("share")))
    }
}

/// A mesma pasta de dados do Tauri (`app_data_dir`).
pub fn data_dir() -> Option<PathBuf> {
    user_data().map(|d| d.join(IDENT))
}

/// A mesma pasta de registro do Tauri (`app_log_dir`).
pub fn log_dir() -> Option<PathBuf> {
    let base = if cfg!(windows) { env_dir("LOCALAPPDATA") } else { user_data() };
    base.map(|d| d.join(IDENT).join("logs"))
}

pub fn inbox_file(data: &Path) -> PathBuf {
    data.join("avisos-do-launcher.jsonl")
}

/// Deixa um recado para a central de notificações.
pub fn push_inbox(data: &Path, item: &InboxItem) -> std::io::Result<()> {
    std::fs::create_dir_all(data)?;
    let mut f = std::fs::OpenOptions::new().create(true).append(true).open(inbox_file(data))?;
    let line = serde_json::to_string(item).map_err(std::io::Error::other)?;
    writeln!(f, "{line}")
}

/// Lê e apaga os recados (linhas estragadas ficam de fora).
pub fn take_inbox(data: &Path) -> Vec<InboxItem> {
    let file = inbox_file(data);
    let Ok(text) = std::fs::read_to_string(&file) else { return Vec::new() };
    let _ = std::fs::remove_file(&file);
    text.lines().filter_map(|l| serde_json::from_str(l).ok()).collect()
}

/// O Lumen passa a vez ao launcher, se ele estiver junto do programa: o
/// launcher abre o Lumen de novo e fica de olho. No desenvolvimento, só com
/// `LUMEN_LAUNCHER_DEV=1`.
#[cfg(any(target_os = "linux", windows))]
pub fn hand_off() {
    if std::env::var_os(ENV).is_some() || std::env::var_os(ENV_SKIP).is_some() {
        return;
    }
    if cfg!(debug_assertions) && std::env::var_os(ENV_DEV).is_none() {
        return;
    }
    let Ok(me) = std::env::current_exe() else { return };
    let launcher = me.with_file_name(if cfg!(windows) { "lumen-launcher.exe" } else { "lumen-launcher" });
    if !launcher.is_file() {
        return;
    }
    let mut cmd = std::process::Command::new(&launcher);
    cmd.args(std::env::args_os().skip(1));
    // `exec` só volta se falhar: aí o Lumen segue sozinho.
    #[cfg(unix)]
    let err = std::os::unix::process::CommandExt::exec(&mut cmd);
    // O Windows não tem `exec`: abre o launcher e sai.
    #[cfg(windows)]
    let err = match cmd.spawn() {
        Ok(_) => std::process::exit(0),
        Err(e) => e,
    };
    eprintln!("o launcher não abriu ({err}); o Lumen segue sem ele");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inbox_keeps_messages_until_read() {
        let dir = tempfile::tempdir().unwrap();
        let a = InboxItem { at_ms: 1, level: Level::Warn, kind: "crash".into(), title: "Caiu".into(), body: "código 101".into(), toast: false };
        let b = InboxItem { at_ms: 2, level: Level::Info, kind: "launcher".into(), title: "Oi".into(), body: String::new(), toast: true };
        push_inbox(dir.path(), &a).unwrap();
        push_inbox(dir.path(), &b).unwrap();
        std::fs::OpenOptions::new().append(true).open(inbox_file(dir.path())).unwrap().write_all(b"estragada\n").unwrap();
        assert_eq!(take_inbox(dir.path()), vec![a, b]);
        assert!(take_inbox(dir.path()).is_empty(), "lidos, somem");
    }

    #[test]
    fn messages_are_tagged_json() {
        let m = ToLauncher::Alive { screens: vec!["main".into()] };
        let s = serde_json::to_string(&m).unwrap();
        assert_eq!(s, r#"{"type":"alive","screens":["main"]}"#);
        assert_eq!(serde_json::from_str::<ToLauncher>(&s).unwrap(), m);
        let w = FromLauncher::Welcome { install: Install { state: InstallState::Offer, path: "/x".into(), installed: String::new() }, update: Update::default() };
        let s = serde_json::to_string(&w).unwrap();
        assert!(s.starts_with(r#"{"type":"welcome","install":{"state":"offer","path":"/x","installed":""},"update":{"state":"off""#), "{s}");
        // Launcher antigo, sem a atualização: continua entendendo.
        let old = r#"{"type":"welcome","install":{"state":"installed","path":"/x"}}"#;
        assert!(matches!(serde_json::from_str::<FromLauncher>(old).unwrap(), FromLauncher::Welcome { update, .. } if update.state == UpdateState::Off));
    }

    #[test]
    fn compares_versions() {
        assert!(newer("0.2.0", "0.1.9"));
        assert!(newer("0.10.0", "0.9.3"), "número, não texto");
        assert!(newer("1.0", "0.99.99"));
        assert!(newer("v1.2.1", "1.2"));
        assert!(!newer("0.1.0", "0.1.0"));
        assert!(!newer("0.1.0", "0.2.0"));
        assert!(newer("1.0.0", "1.0.0-beta"));
        assert!(!newer("1.0.0-beta", "1.0.0"));
    }
}
