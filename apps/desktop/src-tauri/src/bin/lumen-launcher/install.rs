//! Instalação do AppImage na pasta pessoal, como no Windows:
//!
//! - aberto de um arquivo solto, o Lumen pergunta se instala (na janelinha de
//!   abertura); instalado, fecha e abre o programa instalado;
//! - instalar **extrai** o AppImage em `~/.local/share/lumen/programa/` (o
//!   próprio runtime do AppImage extrai, `extract`): abre mais rápido, sem
//!   montar nada (FUSE) e sem descomprimir a cada abertura. Abre por
//!   `programa/AppRun`;
//! - arquivo mais novo que o instalado: pergunta se atualiza; igual ou mais
//!   antigo: abre direto o instalado e avisa;
//! - a versão de antes fica guardada (`programa.anterior/`) e o banco é
//!   copiado antes de trocar: se a nova não abrir, `update.rs` volta atrás.
//!
//! Instalação antiga (o AppImage inteiro em `Lumen.AppImage`): vale como
//! instalada e vira pasta na próxima troca.
//!
//! **No Windows** quem instala é o instalador (.exe, NSIS): a pasta do programa é
//! a deste launcher, com o `uninstall.exe` ao lado, e a versão de antes fica em
//! `<pasta>.anterior`. Atalhos e remoção são dele.
//!
//! Também guarda as escolhas (`launcher.json` na pasta de dados) e abre o
//! próximo programa limpo do ambiente deste AppImage.

use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};

use crate::launch::{self, newer, InboxItem, Install, InstallState, Level};

/// O ícone do atalho no menu (o mesmo do programa).
pub const ICON: &[u8] = include_bytes!("../../../icons/icon.png");
/// Quantas cópias do banco (antes de cada atualização) ficam guardadas.
const KEEP_BACKUPS: usize = 3;
/// O que abre o programa, dentro da pasta dele. No Windows é o próprio launcher.
pub const APP: &str = if cfg!(windows) { "lumen-launcher.exe" } else { "AppRun" };
pub const NO_HOME: &str = "Não achei a pasta pessoal.";

/// O que o launcher guarda (`launcher.json`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Prefs {
    /// Arquivos para os quais a pessoa disse "Agora não".
    #[serde(default)]
    pub declined: Vec<String>,
    /// Versão do programa instalado.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub installed_version: Option<String>,
    /// De que AppImage veio o programa instalado (`fingerprint`): outro arquivo
    /// da mesma versão (outro build) pergunta se troca.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub installed_build: Option<String>,
    /// Não procurar atualizações sozinho.
    #[serde(default)]
    pub manual_updates: bool,
    /// Versões que a pessoa pulou (a procura manual oferece de novo).
    #[serde(default)]
    pub skipped: Vec<String>,
    /// Versões que não abriram e voltaram atrás: nunca mais oferecidas.
    #[serde(default)]
    pub failed: Vec<String>,
    /// Versão baixada e aceita, esperando para entrar.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub staged: Option<Staged>,
    /// Versão que acabou de entrar e ainda não abriu de verdade.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pending: Option<Pending>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Staged {
    pub version: String,
    /// A pasta com a versão já extraída (launcher antigo: o AppImage baixado).
    pub file: String,
    pub size: u64,
    #[serde(default)]
    pub notes: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub build: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Pending {
    /// Versão de antes ("" se não se sabe).
    pub from: String,
    pub to: String,
    /// Pasta com a cópia do banco de antes da troca.
    #[serde(default)]
    pub backup: String,
    #[serde(default)]
    pub notes: String,
    /// O `installed_build` de antes (volta junto se a nova não abrir).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from_build: Option<String>,
}

/// O que fazer ao abrir, antes de abrir o Lumen.
#[derive(Debug, PartialEq)]
pub enum Start {
    Run,
    /// Arquivo baixado igual ou mais antigo que o instalado: abre o instalado.
    OpenInstalled(InboxItem),
}

/// AppImage → pasta pessoal, com atalho no menu de aplicativos.
pub struct Installer {
    /// O AppImage que está rodando (arquivo solto).
    pub appimage: Option<PathBuf>,
    /// Este launcher: dentro de `programa/`, é o Lumen instalado.
    pub exe: Option<PathBuf>,
    /// `~/.local/share/lumen`: o programa instalado e o ícone.
    pub home: Option<PathBuf>,
    /// `~/.local/share/applications`.
    pub menu: Option<PathBuf>,
    pub prefs: Option<PathBuf>,
    /// Pasta de dados do Lumen (banco, recados).
    pub data: Option<PathBuf>,
    /// Esta versão.
    pub version: String,
    edit: Mutex<()>,
}

impl Installer {
    pub fn new(appimage: Option<PathBuf>, exe: Option<PathBuf>, user: Option<PathBuf>, data: Option<PathBuf>, version: &str) -> Self {
        Self {
            appimage,
            exe,
            home: user.as_ref().map(|u| u.join("lumen")),
            menu: user.as_ref().map(|u| u.join("applications")),
            prefs: data.as_ref().map(|d| d.join("launcher.json")),
            data,
            version: version.into(),
            edit: Mutex::new(()),
        }
    }

    pub fn from_env() -> Self {
        let appimage = if cfg!(target_os = "linux") {
            std::env::var_os("APPIMAGE").map(PathBuf::from).filter(|p| p.is_absolute() && p.is_file())
        } else {
            None
        };
        Self::new(appimage, std::env::current_exe().ok(), launch::user_data(), launch::data_dir(), env!("CARGO_PKG_VERSION"))
    }

    /// A pasta do programa instalado (o AppImage extraído).
    pub fn program_dir(&self) -> Option<PathBuf> {
        if cfg!(windows) {
            return self.exe.as_ref()?.parent().map(Path::to_path_buf);
        }
        self.home.as_ref().map(|h| h.join("programa"))
    }

    /// A versão de antes da última troca (para voltar se a nova não abrir).
    pub fn previous_dir(&self) -> Option<PathBuf> {
        self.beside("anterior")
    }

    /// Uma pasta ao lado da do programa: `programa.<o quê>`.
    pub fn beside(&self, what: &str) -> Option<PathBuf> {
        let dir = self.program_dir()?;
        let name = dir.file_name()?.to_string_lossy().into_owned();
        Some(dir.with_file_name(format!("{name}.{what}")))
    }

    /// Onde a atualização do Windows é baixada, com a cópia do launcher que a aplica.
    pub fn updates_dir() -> Option<PathBuf> {
        Some(launch::log_dir()?.parent()?.join("atualizacao"))
    }

    /// Instalação antiga: o AppImage inteiro.
    fn legacy(&self) -> Option<PathBuf> {
        self.home.as_ref().map(|h| h.join("Lumen.AppImage"))
    }

    fn legacy_previous(&self) -> Option<PathBuf> {
        self.home.as_ref().map(|h| h.join("Lumen.anterior.AppImage"))
    }

    /// O que abrir para rodar o programa instalado.
    pub fn program(&self) -> Option<PathBuf> {
        let app = self.program_dir()?.join(APP);
        match self.legacy() {
            Some(old) if !app.exists() && old.is_file() => Some(old),
            _ => Some(app),
        }
    }

    fn has_installed(&self) -> bool {
        self.program().is_some_and(|p| p.is_file())
    }

    /// Onde a versão nova é baixada (o AppImage)…
    pub fn staged_file(&self, version: &str) -> Option<PathBuf> {
        if cfg!(windows) {
            return Self::updates_dir().map(|d| d.join(format!("Lumen-{}-setup.exe", safe(version))));
        }
        self.home.as_ref().map(|h| h.join(format!("Lumen-{}.AppImage", safe(version))))
    }

    /// …e onde ela fica extraída, esperando para entrar.
    pub fn staged_dir(&self, version: &str) -> Option<PathBuf> {
        self.home.as_ref().map(|h| h.join(format!("Lumen-{}", safe(version))))
    }

    fn icon(&self) -> Option<PathBuf> {
        self.home.as_ref().map(|h| h.join("lumen.png"))
    }

    /// O nome do arquivo é o da janela (WM_CLASS `lumen-desktop`): assim o
    /// GNOME liga a janela ao atalho e mostra o ícone no dock.
    fn entry(&self) -> Option<PathBuf> {
        self.menu.as_ref().map(|m| m.join("lumen-desktop.desktop"))
    }

    /// Rodando o programa instalado (não um arquivo solto).
    pub fn is_installed_copy(&self) -> bool {
        if cfg!(windows) {
            return self.program_dir().is_some_and(|d| d.join("uninstall.exe").is_file());
        }
        let inside = match (&self.exe, self.program_dir()) {
            (Some(exe), Some(dir)) => match (exe.canonicalize(), dir.canonicalize()) {
                (Ok(exe), Ok(dir)) => exe.starts_with(dir),
                _ => false,
            },
            _ => false,
        };
        inside || matches!((&self.appimage, self.legacy()), (Some(a), Some(l)) if same_file(a, &l))
    }

    pub fn load_prefs(&self) -> Prefs {
        self.prefs.as_ref().and_then(|p| fs::read(p).ok()).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }

    /// Lê, muda e grava as escolhas (um de cada vez).
    pub fn edit<R>(&self, f: impl FnOnce(&mut Prefs) -> R) -> Result<R, String> {
        let _guard = self.edit.lock().unwrap_or_else(|e| e.into_inner());
        let file = self.prefs.as_ref().ok_or("Não achei a pasta de dados.")?;
        let mut prefs = self.load_prefs();
        let r = f(&mut prefs);
        fs::create_dir_all(file.parent().unwrap_or(Path::new("."))).map_err(|e| e.to_string())?;
        let tmp = file.with_extension("json.tmp");
        fs::write(&tmp, serde_json::to_vec_pretty(&prefs).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
        fs::rename(&tmp, file).map_err(|e| e.to_string())?;
        Ok(r)
    }

    /// Recado para a central de notificações (o Lumen lê ao abrir).
    pub fn note(&self, item: InboxItem) {
        if let Some(data) = &self.data {
            let _ = launch::push_inbox(data, &item);
        }
    }

    pub fn info(&self) -> Install {
        let Some(dir) = self.program_dir() else { return Install::default() };
        let path = dir.to_string_lossy().into_owned();
        if self.is_installed_copy() {
            return Install { state: InstallState::Installed, path, installed: self.version.clone() };
        }
        let Some(src) = &self.appimage else { return Install::default() };
        let prefs = self.load_prefs();
        let declined = prefs.declined.iter().any(|d| Path::new(d) == src);
        if !self.has_installed() {
            let state = if declined { InstallState::Declined } else { InstallState::Offer };
            return Install { state, path, installed: String::new() };
        }
        let installed = prefs.installed_version.clone().unwrap_or_default();
        let state = if !installed.is_empty() && !newer(&self.version, &installed) && !self.other_build(src, &prefs) {
            InstallState::Installed
        } else if declined {
            InstallState::Declined
        } else {
            InstallState::Upgrade
        };
        Install { state, path, installed }
    }

    /// Arquivo baixado igual ou mais antigo que o instalado: não tem o que
    /// perguntar, abre o instalado (e avisa por quê).
    pub fn startup(&self) -> Start {
        let Some(src) = &self.appimage else { return Start::Run };
        if self.is_installed_copy() || !self.has_installed() {
            return Start::Run;
        }
        // Instalado de um jeito que não sabemos a versão: pergunta (atualizar).
        let prefs = self.load_prefs();
        let Some(installed) = prefs.installed_version.clone() else { return Start::Run };
        if newer(&self.version, &installed) || self.other_build(src, &prefs) {
            return Start::Run;
        }
        let v = &self.version;
        let (title, body) = if newer(&installed, v) {
            ("O Lumen instalado é mais novo", format!("O arquivo que você abriu é a versão {v}; a instalada é a {installed}. Abrimos a instalada."))
        } else {
            (
                "Esta versão já está instalada",
                format!("Você abriu o arquivo baixado, mas o Lumen {v} já está instalado. Abrimos o do menu de aplicativos; o arquivo baixado já pode ser apagado."),
            )
        };
        Start::OpenInstalled(InboxItem::new(Level::Info, "launcher", title, &body, true))
    }

    /// Mesma versão, mas outro arquivo (outro build): pergunta se troca.
    fn other_build(&self, src: &Path, prefs: &Prefs) -> bool {
        let installed = prefs.installed_version.as_deref().unwrap_or_default();
        if newer(installed, &self.version) || newer(&self.version, installed) {
            return false;
        }
        let known = match &prefs.installed_build {
            Some(b) => Some(b.clone()),
            // Instalação antiga: compara com o AppImage instalado.
            None => self.legacy().filter(|l| l.is_file()).and_then(|l| fingerprint(&l)),
        };
        known.is_none() || fingerprint(src) != known
    }

    /// Instala este AppImage (ou troca o instalado por ele). Trocando, a versão
    /// de antes e o banco ficam guardados até a nova abrir.
    pub fn install(&self) -> Result<Install, String> {
        let mut pending = None;
        let mut build = self.load_prefs().installed_build;
        if !self.is_installed_copy() {
            let src = self.appimage.as_ref().ok_or("Só o AppImage se instala por aqui.")?;
            let home = self.home.as_ref().ok_or(NO_HOME)?;
            let before = self.info();
            let fresh = home.join("programa.novo");
            extract(src, &fresh)?;
            let had = self.has_installed();
            let undo = |e: String| {
                let _ = remove_tree(&fresh);
                e
            };
            let backup = if had { backup_data(self.data.as_deref(), &self.version).map_err(undo)? } else { String::new() };
            self.swap_in(&fresh).map_err(undo)?;
            if had {
                pending = Some(Pending { from: before.installed.clone(), to: self.version.clone(), backup, notes: String::new(), from_build: build });
            }
            build = fingerprint(src);
        }
        let program = self.program().ok_or(NO_HOME)?;
        self.write_shortcut(&program)?;
        let version = self.version.clone();
        self.edit(|p| {
            p.installed_version = Some(version.clone());
            p.installed_build = build;
            p.pending = pending;
            // Uma versão baixada que não é mais nova que esta não serve mais.
            if p.staged.as_ref().is_some_and(|s| !newer(&s.version, &version)) {
                if let Some(s) = p.staged.take() {
                    let _ = remove_tree(Path::new(&s.file));
                }
            }
        })?;
        Ok(self.info())
    }

    /// Põe `fresh` (uma versão extraída) no lugar do programa instalado. O de
    /// agora vira `programa.anterior/` (a instalação antiga, um AppImage
    /// inteiro, é extraída para lá). Se algo falhar, o de agora fica.
    #[cfg(not(windows))]
    pub fn swap_in(&self, fresh: &Path) -> Result<(), String> {
        let (dir, prev) = (self.program_dir().ok_or(NO_HOME)?, self.previous_dir().ok_or(NO_HOME)?);
        let had = dir.join("AppRun").is_file();
        if had {
            remove_tree(&prev)
                .and_then(|()| fs::rename(&dir, &prev))
                .map_err(|e| format!("Não consegui guardar a versão de antes: {e}"))?;
        } else {
            if let Some(old) = self.legacy().filter(|l| l.is_file()) {
                extract(&old, &prev)?;
            }
            // Pasta sem o programa (sobra de alguma tentativa): sai.
            remove_tree(&dir).map_err(|e| format!("Não consegui limpar a pasta do programa: {e}"))?;
        }
        if let Err(e) = fs::rename(fresh, &dir) {
            if had {
                let _ = fs::rename(&prev, &dir);
            }
            return Err(format!("Não consegui pôr o programa no lugar: {e}"));
        }
        // A instalação antiga já virou pasta.
        for old in [self.legacy(), self.legacy_previous()].into_iter().flatten() {
            let _ = fs::remove_file(old);
        }
        Ok(())
    }

    /// Instala a versão nova (`fresh`, o instalador) na pasta do programa. A de
    /// agora vira `<pasta>.anterior`; se algo falhar, ela volta. Só funciona de
    /// fora da pasta, com o Lumen fechado (`update::from_outside`).
    #[cfg(windows)]
    pub fn swap_in(&self, fresh: &Path) -> Result<(), String> {
        self.swap_with(|dir| run_setup(fresh, dir))
    }

    #[cfg(windows)]
    pub fn swap_with(&self, setup: impl FnOnce(&Path) -> Result<(), String>) -> Result<(), String> {
        let (dir, prev) = (self.program_dir().ok_or(NO_HOME)?, self.previous_dir().ok_or(NO_HOME)?);
        remove_tree(&prev).and_then(|()| move_dir(&dir, &prev)).map_err(|e| format!("Não consegui guardar a versão de antes: {e}"))?;
        let done = setup(&dir).and_then(|()| if dir.join(APP).is_file() { Ok(()) } else { Err("O instalador terminou sem pôr o programa no lugar.".into()) });
        if done.is_err() {
            let _ = remove_tree(&dir);
            move_dir(&prev, &dir).map_err(|e| format!("A versão nova não entrou e a de antes ficou em {}: {e}", prev.display()))?;
        }
        done
    }

    fn write_shortcut(&self, program: &Path) -> Result<(), String> {
        let (Some(icon), Some(entry)) = (self.icon(), self.entry()) else { return Err(NO_HOME.into()) };
        fs::create_dir_all(icon.parent().unwrap_or(Path::new("."))).map_err(|e| e.to_string())?;
        fs::write(&icon, ICON).map_err(|e| format!("Não consegui gravar o ícone: {e}"))?;
        // Atalho que a pessoa mesma fez: fica como está.
        if entry.exists() && !ours(&entry) {
            return Ok(());
        }
        fs::create_dir_all(entry.parent().unwrap_or(Path::new("."))).map_err(|e| e.to_string())?;
        fs::write(&entry, desktop_entry(program, &icon)).map_err(|e| format!("Não consegui criar o atalho no menu: {e}"))
    }

    /// Rodando do programa instalado: refaz o atalho ou o ícone que sumiram e
    /// anota a versão instalada.
    pub fn heal(&self) {
        if !self.is_installed_copy() {
            return;
        }
        if !cfg!(windows) {
            let (Some(program), Some(icon), Some(entry)) = (self.program(), self.icon(), self.entry()) else { return };
            let want = desktop_entry(&program, &icon);
            let stale = !icon.is_file() || (ours(&entry) && fs::read_to_string(&entry).ok().as_deref() != Some(want.as_str())) || !entry.exists();
            if stale {
                let _ = self.write_shortcut(&program);
            }
        }
        if self.load_prefs().installed_version.as_deref() != Some(self.version.as_str()) {
            let v = self.version.clone();
            let _ = self.edit(|p| p.installed_version = Some(v));
        }
    }

    pub fn decline(&self) -> Result<Install, String> {
        let src = self.appimage.as_ref().ok_or("Não é um AppImage.")?.to_string_lossy().into_owned();
        self.edit(|p| {
            if !p.declined.contains(&src) {
                p.declined.push(src);
            }
        })?;
        Ok(self.info())
    }

    /// Tira o programa (e as versões guardadas), o atalho e o ícone. Os dados
    /// (músicas, cultos) ficam.
    pub fn uninstall(&self) -> Result<Install, String> {
        if cfg!(windows) {
            return Err("No Windows, remova o Lumen em Configurações › Aplicativos.".into());
        }
        if let Some(entry) = self.entry().filter(|e| ours(e)) {
            fs::remove_file(&entry).map_err(|e| format!("Não consegui tirar o atalho: {e}"))?;
        }
        let mut gone: Vec<PathBuf> =
            [self.icon(), self.program_dir(), self.previous_dir(), self.legacy(), self.legacy_previous()].into_iter().flatten().collect();
        if let Some(home) = &self.home {
            // Versões baixadas, extrações pela metade.
            for e in fs::read_dir(home).into_iter().flatten().flatten() {
                let name = e.file_name().to_string_lossy().into_owned();
                if name.starts_with("Lumen") || name.starts_with("programa") || name.starts_with(".extraindo-") {
                    gone.push(e.path());
                }
            }
        }
        for p in gone {
            remove_tree(&p).map_err(|e| format!("Não consegui apagar {}: {e}", p.display()))?;
        }
        if let Some(home) = &self.home {
            let _ = fs::remove_dir(home);
        }
        let _ = self.edit(|p| {
            p.installed_version = None;
            p.installed_build = None;
            p.staged = None;
            p.pending = None;
        });
        Ok(self.info())
    }
}

/// Versão só com caracteres seguros para nome de arquivo.
fn safe(version: &str) -> String {
    version.chars().filter(|c| c.is_ascii_alphanumeric() || ".-_".contains(*c)).collect()
}

pub fn same_file(a: &Path, b: &Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    }
}

/// Identidade de um AppImage: o tamanho e os bytes do começo, do meio e do fim
/// (ler 300 MB inteiros a cada abertura seria lento; builds diferentes já
/// diferem no índice do squashfs, no começo e no fim). Não é segurança (essa é
/// a assinatura da atualização): só diz se é outro build.
pub fn fingerprint(file: &Path) -> Option<String> {
    use std::io::{Read, Seek, SeekFrom};
    const CHUNK: u64 = 1 << 20;
    let mut f = fs::File::open(file).ok()?;
    let len = f.metadata().ok()?.len();
    let mut offsets = vec![0, len.saturating_sub(CHUNK) / 2, len.saturating_sub(CHUNK)];
    offsets.dedup();
    // FNV-1a de 64 bits: simples e igual em qualquer versão do programa.
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut buf = Vec::new();
    for at in offsets {
        buf.clear();
        f.seek(SeekFrom::Start(at)).ok()?;
        (&mut f).take(CHUNK).read_to_end(&mut buf).ok()?;
        for b in &buf {
            hash ^= u64::from(*b);
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    Some(format!("{len:x}-{hash:016x}"))
}

/// Extrai um AppImage em `dest` (trocando o que houver lá). Quem extrai é o
/// runtime do próprio AppImage (`--appimage-extract`, sem precisar de FUSE),
/// numa pasta ao lado: só no fim o programa vai para o lugar, para nunca
/// sobrar programa pela metade.
pub fn extract(appimage: &Path, dest: &Path) -> Result<(), String> {
    let parent = dest.parent().ok_or("Pasta do programa inválida.")?;
    let work = parent.join(format!(".extraindo-{}", uuid::Uuid::new_v4().simple()));
    fs::create_dir_all(&work).map_err(|e| format!("Não consegui criar a pasta do programa: {e}"))?;
    let result = run_extract(appimage, &work).and_then(|root| {
        remove_tree(dest).map_err(|e| format!("Não consegui apagar {}: {e}", dest.display()))?;
        fs::rename(&root, dest).map_err(|e| format!("Não consegui pôr o programa no lugar: {e}"))
    });
    let _ = remove_tree(&work);
    result
}

fn run_extract(appimage: &Path, work: &Path) -> Result<PathBuf, String> {
    let mut cmd = Command::new(appimage);
    cmd.arg("--appimage-extract")
        .current_dir(work)
        .env_remove("APPIMAGE_EXTRACT_AND_RUN")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    let out = retry_busy(|| cmd.output()).map_err(|e| format!("Não consegui abrir o pacote para extrair: {e}"))?;
    let root = work.join("squashfs-root");
    if !out.status.success() || !root.join("AppRun").is_file() {
        let err = String::from_utf8_lossy(&out.stderr);
        let why = err.lines().rev().map(str::trim).find(|l| !l.is_empty()).unwrap_or("o pacote não tem o programa");
        return Err(format!("Não consegui extrair o programa ({why})."));
    }
    fix_apprun(&root.join("AppRun"));
    Ok(root)
}

/// O AppRun do linuxdeploy roda os ganchos (GStreamer, GTK) contando com o
/// `APPDIR` que o runtime do AppImage define. Extraído, ninguém define: o
/// gancho do GStreamer mandava procurar plugins em `/usr/lib` (o do GTK se
/// vira sozinho, mas roda depois). O AppRun passa a definir pela própria pasta.
/// `scripts/finalizar-appimage.sh` faz o mesmo no pacote.
fn fix_apprun(app: &Path) {
    const LINE: &str = "this_dir=\"$(readlink -f \"$(dirname \"$0\")\")\"\n";
    const FIX: &str = "export APPDIR=\"$this_dir\"\n";
    // AppRun binário (outro empacotador): não mexe.
    let Ok(text) = fs::read_to_string(app) else { return };
    if text.contains(FIX) || !text.contains(LINE) {
        return;
    }
    let _ = fs::write(app, text.replacen(LINE, &format!("{LINE}{FIX}"), 1));
}

/// Apaga uma pasta inteira ou um arquivo (o que não existe já está apagado).
pub fn remove_tree(p: &Path) -> std::io::Result<()> {
    let r = match fs::symlink_metadata(p) {
        Ok(m) if m.is_dir() => fs::remove_dir_all(p),
        Ok(_) => fs::remove_file(p),
        Err(e) => Err(e),
    };
    match r {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        r => r,
    }
}

/// Muda uma pasta de nome. No Windows isso falha enquanto alguém ainda segura um
/// arquivo dela (o Lumen acabou de fechar, o antivírus está lendo): insiste.
pub fn move_dir(from: &Path, to: &Path) -> std::io::Result<()> {
    let mut tries = if cfg!(windows) { 100 } else { 0 };
    loop {
        match fs::rename(from, to) {
            Err(_) if tries > 0 && from.exists() => {
                tries -= 1;
                std::thread::sleep(std::time::Duration::from_millis(200));
            }
            r => return r,
        }
    }
}

/// Roda o instalador: só a barra de progresso, sem perguntas (`/P`), sem refazer
/// os atalhos (`/UPDATE`), na mesma pasta (`/D=`, que o NSIS quer no fim e sem aspas).
#[cfg(windows)]
fn run_setup(setup: &Path, dir: &Path) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    let st = Command::new(setup)
        .args(["/P", "/UPDATE"])
        .raw_arg(format!("/D={}", dir.display()))
        .status()
        .map_err(|e| format!("O instalador não abriu: {e}"))?;
    if st.success() { Ok(()) } else { Err(format!("O instalador parou ({st}).")) }
}

/// Atalho criado pelo launcher (ele pode trocar ou apagar).
fn ours(entry: &Path) -> bool {
    fs::read_to_string(entry).is_ok_and(|s| s.contains("\nX-Lumen-Launcher=true"))
}

#[cfg(unix)]
pub fn make_executable(f: &Path) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(f, fs::Permissions::from_mode(0o755)).map_err(|e| e.to_string())
}

#[cfg(not(unix))]
pub fn make_executable(_f: &Path) -> Result<(), String> {
    Ok(())
}

/// Atalho do menu de aplicativos (padrão freedesktop: GNOME, Cinnamon, KDE…).
fn desktop_entry(program: &Path, icon: &Path) -> String {
    let p = program.to_string_lossy();
    let quoted = p.replace('\\', "\\\\").replace('"', "\\\"").replace('`', "\\`").replace('$', "\\$");
    format!(
        "[Desktop Entry]\nType=Application\nName=Lumen\nGenericName=Apresentação para igrejas\n\
         Comment=Letras, Bíblia, vídeos e telões para o culto\nExec=\"{quoted}\"\nTryExec={p}\nIcon={}\n\
         StartupWMClass=lumen-desktop\nCategories=Office;Presentation;\nTerminal=false\nX-Lumen-Launcher=true\n",
        icon.display()
    )
}

// ---------------------------------------------------------------- cópia do banco

/// Arquivos do banco (com o diário do SQLite, se houver).
const DB_FILES: &[&str] = &["lumen.db", "lumen.db-wal", "lumen.db-shm"];

/// Copia o banco antes de trocar de versão. Devolve a pasta da cópia.
pub fn backup_data(data: Option<&Path>, label: &str) -> Result<String, String> {
    let Some(data) = data else { return Ok(String::new()) };
    let root = data.join("copias-antes-de-atualizar");
    let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S");
    let dir = root.join(format!("{stamp}-para-{label}"));
    fs::create_dir_all(&dir).map_err(|e| format!("Não consegui criar a cópia dos dados: {e}"))?;
    for name in DB_FILES {
        let f = data.join(name);
        if f.is_file() {
            fs::copy(&f, dir.join(name)).map_err(|e| format!("Não consegui copiar os dados ({name}): {e}"))?;
        }
    }
    // Só as mais recentes ficam.
    let mut old: Vec<PathBuf> = fs::read_dir(&root).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
    old.sort();
    while old.len() > KEEP_BACKUPS {
        let _ = fs::remove_dir_all(old.remove(0));
    }
    Ok(dir.to_string_lossy().into_owned())
}

/// Põe de volta o banco copiado por `backup_data`.
pub fn restore_data(data: Option<&Path>, backup: &str) -> Result<(), String> {
    let (Some(data), false) = (data, backup.is_empty()) else { return Ok(()) };
    let dir = Path::new(backup);
    if !dir.join("lumen.db").is_file() {
        return Ok(());
    }
    for name in DB_FILES {
        let _ = fs::remove_file(data.join(name));
    }
    for name in DB_FILES {
        let f = dir.join(name);
        if f.is_file() {
            fs::copy(&f, data.join(name)).map_err(|e| format!("Não consegui pôr os dados de volta ({name}): {e}"))?;
        }
    }
    Ok(())
}

// ---------------------------------------------------------------- abrir o próximo

/// Abre outro programa (o instalado, a versão nova ou a de antes) num grupo de
/// processos próprio, sem as variáveis deste AppImage.
pub fn spawn(program: &Path) -> std::io::Result<Child> {
    let mut cmd = Command::new(program);
    let appdir = std::env::var("APPDIR").ok().filter(|d| d.len() > 1);
    for (k, v) in successor_env(std::env::vars_os(), appdir.as_deref()) {
        match v {
            Some(v) => cmd.env(k, v),
            None => cmd.env_remove(k),
        };
    }
    cmd.stdin(Stdio::null());
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        cmd.process_group(0);
    }
    retry_busy(|| cmd.spawn())
}

/// Abre um programa e tenta de novo se o sistema disser que ele está ocupado
/// (ETXTBSY): acabou de ser gravado e outro processo, no meio de abrir outro
/// programa, ainda o segura aberto por um instante.
pub fn retry_busy<T>(mut f: impl FnMut() -> std::io::Result<T>) -> std::io::Result<T> {
    let mut tries = 0;
    loop {
        match f() {
            Err(e) if cfg!(target_os = "linux") && e.raw_os_error() == Some(26) && tries < 20 => {
                tries += 1;
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
            r => return r,
        }
    }
}

/// O que mudar no ambiente para abrir outro AppImage. O daqui (montado em
/// `APPDIR`) some: variáveis que apontam para dentro dele saem e listas
/// (`PATH`, `XDG_DATA_DIRS`…) perdem só esses pedaços. Senão o próximo
/// carregaria bibliotecas deste, que vai ser desmontado.
fn successor_env(vars: impl Iterator<Item = (OsString, OsString)>, appdir: Option<&str>) -> Vec<(OsString, Option<OsString>)> {
    const DROP: &[&str] = &["APPIMAGE", "APPDIR", "ARGV0", "OWD", launch::ENV, "LUMEN_OPEN_SCREENS"];
    let mut out = Vec::new();
    for (k, v) in vars {
        if DROP.iter().any(|d| k == *d) {
            out.push((k, None));
            continue;
        }
        let (Some(dir), Some(value)) = (appdir, v.to_str()) else { continue };
        if !value.contains(dir) {
            continue;
        }
        let kept: Vec<&str> = value.split(':').filter(|p| !p.is_empty() && !p.starts_with(dir)).collect();
        out.push((k, (!kept.is_empty()).then(|| OsString::from(kept.join(":")))));
    }
    out
}

/// Só um launcher por vez cuida da instalação e das atualizações (abrir o
/// Lumen duas vezes não pode trocar o programa com outro aberto). Devolve o
/// arquivo travado, que fica travado enquanto ele existir.
#[cfg(target_os = "linux")]
pub fn take_lock(data: &Path) -> Option<fs::File> {
    use std::os::unix::io::AsRawFd;
    fs::create_dir_all(data).ok()?;
    let f = fs::OpenOptions::new().create(true).truncate(false).write(true).open(data.join("launcher.lock")).ok()?;
    // SAFETY: descritor válido, aberto acima.
    let r = unsafe { libc::flock(f.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) };
    (r == 0).then_some(f)
}

#[cfg(not(target_os = "linux"))]
pub fn take_lock(data: &Path) -> Option<fs::File> {
    fs::create_dir_all(data).ok()?;
    let mut o = fs::OpenOptions::new();
    o.create(true).truncate(false).write(true);
    // Sem dividir com ninguém: o segundo que tentar abrir não consegue.
    #[cfg(windows)]
    std::os::windows::fs::OpenOptionsExt::share_mode(&mut o, 0);
    o.open(data.join("launcher.lock")).ok()
}

#[cfg(test)]
pub mod tests {
    use super::*;

    #[cfg(unix)]
    pub fn installer(root: &Path, appimage: &Path, version: &str) -> Installer {
        Installer::new(Some(appimage.to_path_buf()), None, Some(root.join("share")), Some(root.join("data")), version)
    }

    /// O Lumen instalado rodando (o launcher dentro de `programa/`).
    pub fn running_installed(root: &Path, version: &str) -> Installer {
        let exe = root.join("share/lumen/programa/usr/bin/lumen-launcher");
        file(&exe, b"");
        Installer::new(None, Some(exe), Some(root.join("share")), Some(root.join("data")), version)
    }

    pub fn file(path: &Path, bytes: &[u8]) -> PathBuf {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, bytes).unwrap();
        path.to_path_buf()
    }

    #[cfg(unix)]
    /// Um "AppImage" de mentira: com `--appimage-extract`, cria
    /// `squashfs-root/AppRun` e anota `tag` em `squashfs-root/versao`.
    pub fn appimage(path: &Path, tag: &str) -> PathBuf {
        let script = format!(
            "#!/bin/sh\n[ \"$1\" = --appimage-extract ] || exit 1\nmkdir -p squashfs-root/usr/bin\n\
             printf '#!/bin/sh\\nexit 0\\n' > squashfs-root/AppRun\nchmod 755 squashfs-root/AppRun\necho {tag} > squashfs-root/versao\n"
        );
        file(path, script.as_bytes());
        make_executable(path).unwrap();
        path.to_path_buf()
    }

    #[cfg(unix)]
    pub fn tag(dir: &Path) -> String {
        fs::read_to_string(dir.join("versao")).unwrap_or_default().trim().to_string()
    }

    #[cfg(unix)]
    #[test]
    fn installs_extracted_with_shortcut_and_removes_everything() {
        let root = tempfile::tempdir().unwrap();
        let src = appimage(&root.path().join("Downloads/Lumen_0.1.0_amd64.AppImage"), "v1");
        let i = installer(root.path(), &src, "0.1.0");
        assert_eq!(i.info().state, InstallState::Offer);

        let got = i.install().unwrap();
        let dir = root.path().join("share/lumen/programa");
        assert_eq!(got, Install { state: InstallState::Installed, path: dir.to_string_lossy().into(), installed: "0.1.0".into() });
        assert_eq!(tag(&dir), "v1", "extraído na pasta do programa");
        assert_eq!(i.program().unwrap(), dir.join("AppRun"));
        let entry = fs::read_to_string(root.path().join("share/applications/lumen-desktop.desktop")).unwrap();
        assert!(entry.contains(&format!("Exec=\"{}\"\n", dir.join("AppRun").display())), "{entry}");
        assert!(entry.contains("StartupWMClass=lumen-desktop\n"));
        assert_eq!(fs::read(root.path().join("share/lumen/lumen.png")).unwrap(), ICON);
        let prefs = i.load_prefs();
        assert_eq!(prefs.pending, None, "instalação nova não tem o que voltar");
        assert_eq!(prefs.installed_build, fingerprint(&src));
        let left: Vec<_> = fs::read_dir(root.path().join("share/lumen")).unwrap().flatten().map(|e| e.file_name()).collect();
        assert_eq!(left.len(), 2, "só o programa e o ícone: {left:?}");

        fs::create_dir_all(root.path().join("share/lumen/Lumen-0.2.0/usr")).unwrap();
        file(&root.path().join("share/lumen/Lumen-0.3.0.AppImage"), b"baixando");
        i.uninstall().unwrap();
        assert!(!dir.exists() && !root.path().join("share/applications/lumen-desktop.desktop").exists());
        assert!(!root.path().join("share/lumen").exists(), "a pasta some, com as versões baixadas");
        assert_eq!(i.info().state, InstallState::Offer);
        assert_eq!(i.load_prefs().installed_version, None);
    }

    #[cfg(unix)]
    #[test]
    fn a_file_that_does_not_extract_changes_nothing() {
        let root = tempfile::tempdir().unwrap();
        installer(root.path(), &appimage(&root.path().join("v1.AppImage"), "v1"), "0.1.0").install().unwrap();
        let broken = file(&root.path().join("v2.AppImage"), b"#!/bin/sh\necho 'disco cheio' >&2\nexit 1\n");
        make_executable(&broken).unwrap();
        let e = installer(root.path(), &broken, "0.2.0").install().unwrap_err();
        assert!(e.contains("disco cheio"), "{e}");
        let home = root.path().join("share/lumen");
        assert_eq!(tag(&home.join("programa")), "v1", "a instalada fica");
        let left: Vec<_> = fs::read_dir(&home).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
        assert!(left.iter().all(|n| n == "programa" || n == "lumen.png"), "nada pela metade: {left:?}");
    }

    #[cfg(unix)]
    #[test]
    fn declined_file_is_not_offered_again() {
        let root = tempfile::tempdir().unwrap();
        let src = file(&root.path().join("a.AppImage"), b"x");
        let i = installer(root.path(), &src, "0.1.0");
        assert_eq!(i.decline().unwrap().state, InstallState::Declined);
        let other = installer(root.path(), &file(&root.path().join("b.AppImage"), b"y"), "0.1.0");
        assert_eq!(other.info().state, InstallState::Offer, "outro arquivo (versão nova baixada) pergunta de novo");
    }

    #[cfg(unix)]
    #[test]
    fn downloaded_file_compared_with_the_installed_version() {
        let root = tempfile::tempdir().unwrap();
        installer(root.path(), &appimage(&root.path().join("Lumen_0.2.0.AppImage"), "v2"), "0.2.0").install().unwrap();

        let same = installer(root.path(), &appimage(&root.path().join("de-novo.AppImage"), "v2"), "0.2.0");
        assert_eq!(same.info().state, InstallState::Installed);
        let Start::OpenInstalled(note) = same.startup() else { panic!("igual: abre o instalado") };
        assert_eq!(note.title, "Esta versão já está instalada");
        assert!(note.toast);

        // Mesma versão, outro build (quem gera os pacotes testando): pergunta.
        let rebuilt = installer(root.path(), &appimage(&root.path().join("rebuild.AppImage"), "v2-de-novo"), "0.2.0");
        assert_eq!(rebuilt.startup(), Start::Run);
        assert_eq!(rebuilt.info().state, InstallState::Upgrade);

        let old = installer(root.path(), &appimage(&root.path().join("Lumen_0.1.0.AppImage"), "v1"), "0.1.0");
        let Start::OpenInstalled(note) = old.startup() else { panic!("mais antigo: abre o instalado") };
        assert!(note.body.contains("versão 0.1.0; a instalada é a 0.2.0"), "{}", note.body);

        let new = installer(root.path(), &appimage(&root.path().join("Lumen_0.3.0.AppImage"), "v3"), "0.3.0");
        assert_eq!(new.startup(), Start::Run);
        assert_eq!(new.info(), Install { state: InstallState::Upgrade, path: new.program_dir().unwrap().to_string_lossy().into(), installed: "0.2.0".into() });

        // Instalado sem a versão anotada (launcher antigo): pergunta.
        new.edit(|p| p.installed_version = None).unwrap();
        assert_eq!(new.startup(), Start::Run);
        assert_eq!(new.info().state, InstallState::Upgrade);
    }

    #[cfg(unix)]
    #[test]
    fn upgrade_keeps_the_previous_version_and_the_data() {
        let root = tempfile::tempdir().unwrap();
        let data = root.path().join("data");
        let v1 = appimage(&root.path().join("v1.AppImage"), "v1");
        installer(root.path(), &v1, "0.1.0").install().unwrap();
        file(&data.join("lumen.db"), b"banco");
        let new = installer(root.path(), &appimage(&root.path().join("v2.AppImage"), "v2"), "0.2.0");
        new.install().unwrap();
        assert_eq!(tag(&new.program_dir().unwrap()), "v2");
        assert_eq!(tag(&new.previous_dir().unwrap()), "v1");
        let p = new.load_prefs().pending.unwrap();
        assert_eq!((p.from.as_str(), p.to.as_str()), ("0.1.0", "0.2.0"));
        assert_eq!(p.from_build, fingerprint(&v1), "para voltar a saber de que arquivo veio");
        assert_eq!(fs::read(Path::new(&p.backup).join("lumen.db")).unwrap(), b"banco");
        assert_eq!(new.load_prefs().installed_version.as_deref(), Some("0.2.0"));
    }

    #[cfg(unix)]
    #[test]
    fn old_install_becomes_a_folder() {
        // Instalado por um launcher antigo: o AppImage inteiro.
        let root = tempfile::tempdir().unwrap();
        let home = root.path().join("share/lumen");
        let legacy = appimage(&home.join("Lumen.AppImage"), "antigo");
        file(&home.join("Lumen.anterior.AppImage"), b"bem antigo");
        let src = appimage(&root.path().join("de-novo.AppImage"), "antigo");
        let same = installer(root.path(), &src, "0.2.0");
        same.edit(|p| p.installed_version = Some("0.2.0".into())).unwrap();
        assert_eq!(same.info().state, InstallState::Installed, "o mesmo arquivo do instalado");
        assert_eq!(same.program().unwrap(), legacy, "abre o AppImage instalado");
        assert!(installer(root.path(), &legacy, "0.2.0").is_installed_copy());

        let new = installer(root.path(), &appimage(&root.path().join("v3.AppImage"), "v3"), "0.3.0");
        new.install().unwrap();
        assert_eq!(tag(&home.join("programa")), "v3");
        assert_eq!(tag(&home.join("programa.anterior")), "antigo", "a antiga extraída, para poder voltar");
        assert!(!legacy.exists() && !home.join("Lumen.anterior.AppImage").exists());
        assert!(new.load_prefs().pending.is_some());
    }

    #[cfg(unix)]
    #[test]
    fn leaves_a_shortcut_made_by_the_person_alone() {
        let root = tempfile::tempdir().unwrap();
        let src = appimage(&root.path().join("a.AppImage"), "v1");
        let entry = file(&root.path().join("share/applications/lumen-desktop.desktop"), b"[Desktop Entry]\nName=Meu Lumen\n");
        let i = installer(root.path(), &src, "0.1.0");
        i.install().unwrap();
        i.uninstall().unwrap();
        assert_eq!(fs::read_to_string(&entry).unwrap(), "[Desktop Entry]\nName=Meu Lumen\n");
    }

    #[cfg(unix)]
    #[test]
    fn heals_a_missing_shortcut_when_running_the_installed_copy() {
        let root = tempfile::tempdir().unwrap();
        let src = appimage(&root.path().join("a.AppImage"), "v1");
        installer(root.path(), &src, "0.1.0").install().unwrap();
        let entry = root.path().join("share/applications/lumen-desktop.desktop");
        fs::remove_file(&entry).unwrap();
        installer(root.path(), &src, "0.1.0").heal();
        assert!(!entry.exists(), "rodando de outro arquivo não mexe");
        let installed = running_installed(root.path(), "0.1.1");
        assert!(installed.is_installed_copy());
        assert_eq!(installed.info().state, InstallState::Installed);
        installed.heal();
        assert!(entry.exists());
        assert_eq!(installed.load_prefs().installed_version.as_deref(), Some("0.1.1"), "anota a versão de verdade");
    }

    #[test]
    fn data_copy_goes_back_and_only_the_last_ones_stay() {
        let root = tempfile::tempdir().unwrap();
        let data = root.path().join("data");
        file(&data.join("lumen.db"), b"antes");
        let b = backup_data(Some(&data), "0.2.0").unwrap();
        fs::write(data.join("lumen.db"), b"depois").unwrap();
        file(&data.join("lumen.db-wal"), b"diario");
        restore_data(Some(&data), &b).unwrap();
        assert_eq!(fs::read(data.join("lumen.db")).unwrap(), b"antes");
        assert!(!data.join("lumen.db-wal").exists(), "o diário da versão nova não fica");
        for i in 0..5 {
            let dir = data.join(format!("copias-antes-de-atualizar/2026010{i}-000000-para-x"));
            fs::create_dir_all(dir).unwrap();
        }
        backup_data(Some(&data), "0.3.0").unwrap();
        assert_eq!(fs::read_dir(data.join("copias-antes-de-atualizar")).unwrap().count(), KEEP_BACKUPS);
    }

    /// Com o AppImage de verdade (fica de fora do `cargo test` comum):
    /// `LUMEN_TEST_APPIMAGE=$(ls target/release/bundle/appimage/*.AppImage)
    /// cargo test -p lumen-desktop --bin lumen-launcher real_appimage -- --ignored`
    /// (depois do `scripts/finalizar-appimage.sh`).
    /// Usa uns 2 GB de disco em `target/teste-instalacao` (apagada no fim).
    #[cfg(target_os = "linux")]
    #[test]
    #[ignore]
    fn real_appimage_installs_over_an_old_install() {
        // Caminho relativo: a partir da raiz do repositório.
        let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
        let src = repo.join(std::env::var("LUMEN_TEST_APPIMAGE").expect("LUMEN_TEST_APPIMAGE")).canonicalize().unwrap();
        let root = repo.join("target/teste-instalacao");
        let _ = remove_tree(&root);
        let home = root.join("share/lumen");
        // Instalação antiga: o próprio AppImage copiado inteiro, versão 0.0.1.
        fs::create_dir_all(&home).unwrap();
        fs::copy(&src, home.join("Lumen.AppImage")).unwrap();
        let i = installer(&root, &src, "9.9.9");
        i.edit(|p| p.installed_version = Some("0.0.1".into())).unwrap();
        assert_eq!(i.info().state, InstallState::Upgrade);
        let t = std::time::Instant::now();
        i.install().unwrap();
        eprintln!("instalou (com a migração) em {:.1} s", t.elapsed().as_secs_f32());
        let dir = home.join("programa");
        for f in ["AppRun", "usr/bin/lumen-desktop", "usr/bin/lumen-launcher", "usr/bin/ffmpeg", "usr/bin/pdftoppm", "usr/bin/pdftotext", "apprun-hooks/linuxdeploy-plugin-gstreamer.sh", "usr/lib/gstreamer-1.0/libgstapp.so", "usr/lib/libmpv.so"] {
            assert!(dir.join(f).exists(), "falta {f}");
        }
        for f in ["usr/lib/gstreamer-1.0/libgstges.so", "usr/lib/gstreamer-1.0/libgstgtk4.so", "usr/lib/libpython3.13.so.1.0"] {
            assert!(!dir.join(f).exists(), "{f} derruba a tela: scripts/finalizar-appimage.sh tira");
        }
        let apprun = fs::read_to_string(dir.join("AppRun")).unwrap();
        assert!(apprun.contains("export APPDIR=\"$this_dir\"\n"), "AppRun sem APPDIR: {apprun}");
        assert!(home.join("programa.anterior/AppRun").is_file(), "a antiga virou pasta");
        assert!(!home.join("Lumen.AppImage").exists());
        // Os programas de dentro rodam só com as bibliotecas do pacote.
        for (prog, arg) in [("ffmpeg", "-version"), ("pdftoppm", "-v"), ("pdftotext", "-v")] {
            let out = Command::new(dir.join("usr/bin").join(prog)).arg(arg).env_clear().output().unwrap();
            assert!(out.status.success() || !out.stderr.is_empty(), "{prog} não rodou");
            let libs = Command::new("ldd").arg(dir.join("usr/bin").join(prog)).output().unwrap();
            let libs = String::from_utf8_lossy(&libs.stdout);
            assert!(!libs.contains("not found"), "{prog}: {libs}");
        }
        let _ = remove_tree(&root);
    }

    #[test]
    fn extracted_apprun_sets_its_own_folder() {
        let root = tempfile::tempdir().unwrap();
        // Como o linuxdeploy gera.
        let text = "#! /usr/bin/env bash\nset -e\n\nthis_dir=\"$(readlink -f \"$(dirname \"$0\")\")\"\n\nsource \"$this_dir\"/apprun-hooks/\"linuxdeploy-plugin-gstreamer.sh\"\nexec \"$this_dir\"/AppRun.wrapped \"$@\"\n";
        let app = file(&root.path().join("AppRun"), text.as_bytes());
        fix_apprun(&app);
        let fixed = fs::read_to_string(&app).unwrap();
        assert!(fixed.contains("\")\"\nexport APPDIR=\"$this_dir\"\n\nsource "), "antes dos ganchos: {fixed}");
        fix_apprun(&app);
        assert_eq!(fs::read_to_string(&app).unwrap(), fixed, "uma vez só");
        let binary = file(&root.path().join("bin"), &[0x7f, b'E', b'L', b'F', 0xff, 0xfe]);
        fix_apprun(&binary);
        assert_eq!(fs::read(&binary).unwrap(), [0x7f, b'E', b'L', b'F', 0xff, 0xfe]);
    }

    #[test]
    fn same_build_same_fingerprint() {
        let root = tempfile::tempdir().unwrap();
        let big: Vec<u8> = (0..3_500_000u32).map(|i| (i % 251) as u8).collect();
        let a = file(&root.path().join("a"), &big);
        let b = file(&root.path().join("b"), &big);
        assert_eq!(fingerprint(&a), fingerprint(&b));
        let mut other = big.clone();
        other[big.len() - 10] ^= 1;
        assert_ne!(fingerprint(&a), fingerprint(&file(&root.path().join("c"), &other)), "o fim mudou");
        assert_ne!(fingerprint(&a), fingerprint(&file(&root.path().join("d"), &big[1..])), "o tamanho mudou");
        assert_eq!(fingerprint(&root.path().join("nada")), None);
    }

    #[test]
    fn desktop_entry_quotes_the_path() {
        let e = desktop_entry(Path::new("/home/ana/Meus $Programas/programa/AppRun"), Path::new("/i.png"));
        assert!(e.contains("Exec=\"/home/ana/Meus \\$Programas/programa/AppRun\"\n"), "{e}");
        assert!(e.contains("TryExec=/home/ana/Meus $Programas/programa/AppRun\n"));
        assert!(e.contains("\nX-Lumen-Launcher=true\n"));
    }

    #[test]
    fn next_program_does_not_inherit_this_appimage() {
        let vars = [
            ("APPIMAGE", "/home/ana/Downloads/Lumen.AppImage"),
            ("APPDIR", "/tmp/.mount_LumenX"),
            ("PATH", "/tmp/.mount_LumenX/usr/bin:/usr/bin:/bin"),
            ("XDG_DATA_DIRS", "/tmp/.mount_LumenX/usr/share:/usr/share"),
            ("GSETTINGS_SCHEMA_DIR", "/tmp/.mount_LumenX//usr/share/glib-2.0/schemas"),
            ("GTK_THEME", "Adwaita:dark"),
            ("HOME", "/home/ana"),
            ("LUMEN_LAUNCHER", "127.0.0.1:1 x"),
        ]
        .map(|(k, v)| (OsString::from(k), OsString::from(v)));
        let got = successor_env(vars.into_iter(), Some("/tmp/.mount_LumenX"));
        let get = |k: &str| got.iter().find(|(n, _)| n == k).map(|(_, v)| v.clone());
        assert_eq!(get("APPIMAGE"), Some(None));
        assert_eq!(get("APPDIR"), Some(None));
        assert_eq!(get("LUMEN_LAUNCHER"), Some(None));
        assert_eq!(get("PATH"), Some(Some("/usr/bin:/bin".into())));
        assert_eq!(get("XDG_DATA_DIRS"), Some(Some("/usr/share".into())));
        assert_eq!(get("GSETTINGS_SCHEMA_DIR"), Some(None));
        assert_eq!(get("GTK_THEME"), None, "o resto fica como está");
        assert_eq!(get("HOME"), None);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn only_one_launcher_takes_care_of_updates() {
        let dir = tempfile::tempdir().unwrap();
        let first = take_lock(dir.path());
        assert!(first.is_some());
        assert!(take_lock(dir.path()).is_none(), "outro launcher aberto");
        drop(first);
        // Outro teste abrindo um programa ao mesmo tempo: a cópia do processo
        // (fork) segura a trava por um instante, até trocar de programa.
        let t = std::time::Instant::now();
        while take_lock(dir.path()).is_none() {
            assert!(t.elapsed() < std::time::Duration::from_secs(2), "a trava não foi solta");
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    }
}
