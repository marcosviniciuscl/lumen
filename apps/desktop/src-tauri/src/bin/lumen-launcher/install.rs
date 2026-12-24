//! Instalação do AppImage na pasta pessoal, como no Windows:
//!
//! - aberto de um arquivo solto, o Lumen pergunta se instala (na janelinha de
//!   abertura); instalado, fecha e abre o programa instalado;
//! - arquivo mais novo que o instalado: pergunta se atualiza; igual ou mais
//!   antigo: abre direto o instalado e avisa;
//! - a versão de antes fica guardada (`Lumen.anterior.AppImage`) e o banco é
//!   copiado antes de trocar: se a nova não abrir, `update.rs` volta atrás.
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

/// O que o launcher guarda (`launcher.json`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Prefs {
    /// Arquivos para os quais a pessoa disse "Agora não".
    #[serde(default)]
    pub declined: Vec<String>,
    /// Versão do programa instalado.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub installed_version: Option<String>,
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
    pub file: String,
    pub size: u64,
    #[serde(default)]
    pub notes: String,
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
    /// O AppImage que está rodando.
    pub appimage: Option<PathBuf>,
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
    pub fn new(appimage: Option<PathBuf>, user: Option<PathBuf>, data: Option<PathBuf>, version: &str) -> Self {
        Self {
            appimage,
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
        Self::new(appimage, launch::user_data(), launch::data_dir(), env!("CARGO_PKG_VERSION"))
    }

    pub fn program(&self) -> Option<PathBuf> {
        self.home.as_ref().map(|h| h.join("Lumen.AppImage"))
    }

    /// A versão de antes da última troca (para voltar se a nova não abrir).
    pub fn previous(&self) -> Option<PathBuf> {
        self.home.as_ref().map(|h| h.join("Lumen.anterior.AppImage"))
    }

    /// Onde a versão nova fica enquanto espera para entrar.
    pub fn staged_file(&self, version: &str) -> Option<PathBuf> {
        let safe: String = version.chars().filter(|c| c.is_ascii_alphanumeric() || ".-_".contains(*c)).collect();
        self.home.as_ref().map(|h| h.join(format!("Lumen-{safe}.AppImage")))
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
        matches!((&self.appimage, self.program()), (Some(a), Some(p)) if same_file(a, &p))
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
        let (Some(src), Some(dst)) = (&self.appimage, self.program()) else { return Install::default() };
        let path = dst.to_string_lossy().into_owned();
        if same_file(src, &dst) {
            return Install { state: InstallState::Installed, path, installed: self.version.clone() };
        }
        let prefs = self.load_prefs();
        let declined = prefs.declined.iter().any(|d| Path::new(d) == src);
        if !dst.is_file() {
            let state = if declined { InstallState::Declined } else { InstallState::Offer };
            return Install { state, path, installed: String::new() };
        }
        let installed = prefs.installed_version.unwrap_or_default();
        let state = if !installed.is_empty() && !newer(&self.version, &installed) && !self.other_build(src, &dst, &installed) {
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
        let (Some(src), Some(dst)) = (&self.appimage, self.program()) else { return Start::Run };
        if same_file(src, &dst) || !dst.is_file() {
            return Start::Run;
        }
        // Instalado de um jeito que não sabemos a versão: pergunta (atualizar).
        let Some(installed) = self.load_prefs().installed_version else { return Start::Run };
        if newer(&self.version, &installed) || self.other_build(src, &dst, &installed) {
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
    fn other_build(&self, src: &Path, dst: &Path, installed: &str) -> bool {
        !newer(installed, &self.version) && !newer(&self.version, installed) && !same_content(src, dst)
    }

    /// Instala este AppImage (ou troca o instalado por ele). Trocando, a versão
    /// de antes e o banco ficam guardados até a nova abrir.
    pub fn install(&self) -> Result<Install, String> {
        let src = self.appimage.as_ref().ok_or("Só o AppImage se instala por aqui.")?;
        let dst = self.program().ok_or("Não achei a pasta pessoal.")?;
        let before = self.info();
        let mut pending = None;
        if !same_file(src, &dst) {
            fs::create_dir_all(dst.parent().unwrap_or(Path::new("."))).map_err(|e| format!("Não consegui criar a pasta do programa: {e}"))?;
            let tmp = dst.with_extension("AppImage.novo");
            fs::copy(src, &tmp).map_err(|e| format!("Não consegui copiar o programa: {e}"))?;
            make_executable(&tmp)?;
            if dst.is_file() {
                let prev = self.previous().ok_or("Não achei a pasta pessoal.")?;
                let backup = backup_data(self.data.as_deref(), &self.version)?;
                fs::rename(&dst, &prev).map_err(|e| format!("Não consegui guardar a versão de antes: {e}"))?;
                pending = Some(Pending { from: before.installed.clone(), to: self.version.clone(), backup, notes: String::new() });
            }
            if let Err(e) = fs::rename(&tmp, &dst) {
                if let Some(prev) = self.previous().filter(|_| pending.is_some()) {
                    let _ = fs::rename(prev, &dst);
                }
                return Err(format!("Não consegui pôr o programa no lugar: {e}"));
            }
        }
        self.write_shortcut(&dst)?;
        let version = self.version.clone();
        self.edit(|p| {
            p.installed_version = Some(version.clone());
            p.pending = pending;
            // Uma versão baixada que não é mais nova que esta não serve mais.
            if p.staged.as_ref().is_some_and(|s| !newer(&s.version, &version)) {
                if let Some(s) = p.staged.take() {
                    let _ = fs::remove_file(s.file);
                }
            }
        })?;
        Ok(self.info())
    }

    fn write_shortcut(&self, program: &Path) -> Result<(), String> {
        let (Some(icon), Some(entry)) = (self.icon(), self.entry()) else { return Err("Não achei a pasta pessoal.".into()) };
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
        let (Some(dst), Some(icon), Some(entry)) = (self.program(), self.icon(), self.entry()) else { return };
        if !self.is_installed_copy() {
            return;
        }
        let want = desktop_entry(&dst, &icon);
        let stale = !icon.is_file() || (ours(&entry) && fs::read_to_string(&entry).ok().as_deref() != Some(want.as_str())) || !entry.exists();
        if stale {
            let _ = self.write_shortcut(&dst);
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
        if let Some(entry) = self.entry().filter(|e| ours(e)) {
            fs::remove_file(&entry).map_err(|e| format!("Não consegui tirar o atalho: {e}"))?;
        }
        let mut files: Vec<PathBuf> = [self.icon(), self.program(), self.previous()].into_iter().flatten().collect();
        if let Some(home) = &self.home {
            // Versões baixadas, cópias pela metade.
            for e in fs::read_dir(home).into_iter().flatten().flatten() {
                let name = e.file_name().to_string_lossy().into_owned();
                if name.starts_with("Lumen") && (name.contains(".AppImage")) {
                    files.push(e.path());
                }
            }
        }
        for f in files {
            match fs::remove_file(&f) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(format!("Não consegui apagar {}: {e}", f.display())),
                _ => {}
            }
        }
        if let Some(home) = &self.home {
            let _ = fs::remove_dir(home);
        }
        let _ = self.edit(|p| {
            p.installed_version = None;
            p.staged = None;
            p.pending = None;
        });
        Ok(self.info())
    }
}

pub fn same_file(a: &Path, b: &Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    }
}

/// Mesmo arquivo: mesmo tamanho e os mesmos bytes no começo, no meio e no fim
/// (ler 300 MB inteiros a cada abertura seria lento; builds diferentes já
/// diferem no índice do squashfs, no começo e no fim).
fn same_content(a: &Path, b: &Path) -> bool {
    use std::io::{Read, Seek, SeekFrom};
    const CHUNK: u64 = 1 << 20;
    let (Ok(mut fa), Ok(mut fb)) = (fs::File::open(a), fs::File::open(b)) else { return false };
    let (Ok(ma), Ok(mb)) = (fa.metadata(), fb.metadata()) else { return false };
    if ma.len() != mb.len() {
        return false;
    }
    let len = ma.len();
    let mut offsets = vec![0, len.saturating_sub(CHUNK) / 2, len.saturating_sub(CHUNK)];
    offsets.dedup();
    let (mut ba, mut bb) = (Vec::new(), Vec::new());
    offsets.into_iter().all(|at| {
        ba.clear();
        bb.clear();
        fa.seek(SeekFrom::Start(at)).is_ok()
            && fb.seek(SeekFrom::Start(at)).is_ok()
            && (&mut fa).take(CHUNK).read_to_end(&mut ba).is_ok()
            && (&mut fb).take(CHUNK).read_to_end(&mut bb).is_ok()
            && ba == bb
    })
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
    cmd.spawn()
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
    fs::OpenOptions::new().create(true).truncate(false).write(true).open(data.join("launcher.lock")).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    pub fn installer(root: &Path, appimage: &Path, version: &str) -> Installer {
        Installer::new(Some(appimage.to_path_buf()), Some(root.join("share")), Some(root.join("data")), version)
    }

    fn file(path: &Path, bytes: &[u8]) -> PathBuf {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, bytes).unwrap();
        path.to_path_buf()
    }

    #[test]
    fn installs_shortcut_and_removes_everything() {
        let root = tempfile::tempdir().unwrap();
        let src = file(&root.path().join("Downloads/Lumen_0.1.0_amd64.AppImage"), b"programa");
        let i = installer(root.path(), &src, "0.1.0");
        assert_eq!(i.info().state, InstallState::Offer);

        let got = i.install().unwrap();
        let dst = root.path().join("share/lumen/Lumen.AppImage");
        assert_eq!(got, Install { state: InstallState::Installed, path: dst.to_string_lossy().into(), installed: "0.1.0".into() });
        assert_eq!(fs::read(&dst).unwrap(), b"programa");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(fs::metadata(&dst).unwrap().permissions().mode() & 0o777, 0o755);
        }
        let entry = fs::read_to_string(root.path().join("share/applications/lumen-desktop.desktop")).unwrap();
        assert!(entry.contains(&format!("Exec=\"{}\"\n", dst.display())), "{entry}");
        assert!(entry.contains("StartupWMClass=lumen-desktop\n"));
        assert_eq!(fs::read(root.path().join("share/lumen/lumen.png")).unwrap(), ICON);
        assert_eq!(i.load_prefs().pending, None, "instalação nova não tem o que voltar");

        file(&root.path().join("share/lumen/Lumen-0.2.0.AppImage"), b"baixada");
        i.uninstall().unwrap();
        assert!(!dst.exists() && !root.path().join("share/applications/lumen-desktop.desktop").exists());
        assert!(!root.path().join("share/lumen").exists(), "a pasta some, com as versões baixadas");
        assert_eq!(i.info().state, InstallState::Offer);
        assert_eq!(i.load_prefs().installed_version, None);
    }

    #[test]
    fn declined_file_is_not_offered_again() {
        let root = tempfile::tempdir().unwrap();
        let src = file(&root.path().join("a.AppImage"), b"x");
        let i = installer(root.path(), &src, "0.1.0");
        assert_eq!(i.decline().unwrap().state, InstallState::Declined);
        let other = installer(root.path(), &file(&root.path().join("b.AppImage"), b"y"), "0.1.0");
        assert_eq!(other.info().state, InstallState::Offer, "outro arquivo (versão nova baixada) pergunta de novo");
    }

    #[test]
    fn downloaded_file_compared_with_the_installed_version() {
        let root = tempfile::tempdir().unwrap();
        installer(root.path(), &file(&root.path().join("Lumen_0.2.0.AppImage"), b"v2"), "0.2.0").install().unwrap();

        let same = installer(root.path(), &file(&root.path().join("de-novo.AppImage"), b"v2"), "0.2.0");
        assert_eq!(same.info().state, InstallState::Installed);
        let Start::OpenInstalled(note) = same.startup() else { panic!("igual: abre o instalado") };
        assert_eq!(note.title, "Esta versão já está instalada");
        assert!(note.toast);

        // Mesma versão, outro build (quem gera os pacotes testando): pergunta.
        let rebuilt = installer(root.path(), &file(&root.path().join("rebuild.AppImage"), b"v2 de novo"), "0.2.0");
        assert_eq!(rebuilt.startup(), Start::Run);
        assert_eq!(rebuilt.info().state, InstallState::Upgrade);

        let old = installer(root.path(), &file(&root.path().join("Lumen_0.1.0.AppImage"), b"v1"), "0.1.0");
        let Start::OpenInstalled(note) = old.startup() else { panic!("mais antigo: abre o instalado") };
        assert!(note.body.contains("versão 0.1.0; a instalada é a 0.2.0"), "{}", note.body);

        let new = installer(root.path(), &file(&root.path().join("Lumen_0.3.0.AppImage"), b"v3"), "0.3.0");
        assert_eq!(new.startup(), Start::Run);
        assert_eq!(new.info(), Install { state: InstallState::Upgrade, path: new.program().unwrap().to_string_lossy().into(), installed: "0.2.0".into() });

        // Instalado sem a versão anotada (launcher antigo): pergunta.
        new.edit(|p| p.installed_version = None).unwrap();
        assert_eq!(new.startup(), Start::Run);
        assert_eq!(new.info().state, InstallState::Upgrade);
    }

    #[test]
    fn upgrade_keeps_the_previous_version_and_the_data() {
        let root = tempfile::tempdir().unwrap();
        let data = root.path().join("data");
        installer(root.path(), &file(&root.path().join("v1.AppImage"), b"v1"), "0.1.0").install().unwrap();
        file(&data.join("lumen.db"), b"banco");
        let new = installer(root.path(), &file(&root.path().join("v2.AppImage"), b"v2"), "0.2.0");
        new.install().unwrap();
        assert_eq!(fs::read(new.program().unwrap()).unwrap(), b"v2");
        assert_eq!(fs::read(new.previous().unwrap()).unwrap(), b"v1");
        let p = new.load_prefs().pending.unwrap();
        assert_eq!((p.from.as_str(), p.to.as_str()), ("0.1.0", "0.2.0"));
        assert_eq!(fs::read(Path::new(&p.backup).join("lumen.db")).unwrap(), b"banco");
        assert_eq!(new.load_prefs().installed_version.as_deref(), Some("0.2.0"));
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

    #[test]
    fn leaves_a_shortcut_made_by_the_person_alone() {
        let root = tempfile::tempdir().unwrap();
        let src = file(&root.path().join("a.AppImage"), b"x");
        let entry = file(&root.path().join("share/applications/lumen-desktop.desktop"), b"[Desktop Entry]\nName=Meu Lumen\n");
        let i = installer(root.path(), &src, "0.1.0");
        i.install().unwrap();
        i.uninstall().unwrap();
        assert_eq!(fs::read_to_string(&entry).unwrap(), "[Desktop Entry]\nName=Meu Lumen\n");
    }

    #[test]
    fn heals_a_missing_shortcut_when_running_the_installed_copy() {
        let root = tempfile::tempdir().unwrap();
        let src = file(&root.path().join("a.AppImage"), b"x");
        installer(root.path(), &src, "0.1.0").install().unwrap();
        let entry = root.path().join("share/applications/lumen-desktop.desktop");
        fs::remove_file(&entry).unwrap();
        installer(root.path(), &src, "0.1.0").heal();
        assert!(!entry.exists(), "rodando de outro arquivo não mexe");
        let installed = installer(root.path(), &root.path().join("share/lumen/Lumen.AppImage"), "0.1.1");
        installed.heal();
        assert!(entry.exists());
        assert_eq!(installed.load_prefs().installed_version.as_deref(), Some("0.1.1"), "anota a versão de verdade");
    }

    #[test]
    fn desktop_entry_quotes_the_path() {
        let e = desktop_entry(Path::new("/home/ana/Meus $Programas/Lumen.AppImage"), Path::new("/i.png"));
        assert!(e.contains("Exec=\"/home/ana/Meus \\$Programas/Lumen.AppImage\"\n"), "{e}");
        assert!(e.contains("TryExec=/home/ana/Meus $Programas/Lumen.AppImage\n"));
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
        assert!(take_lock(dir.path()).is_some());
    }
}
