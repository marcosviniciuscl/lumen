//! Partes das Configurações que precisam do computador: arquivo de
//! registro (log), cópia de segurança, funções dos aparelhos, placas de rede
//! e a limpeza da mídia enviada pelos celulares.

use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Mutex, OnceLock, RwLock,
    },
    time::Duration,
};

use lumen_core::{pairing::Role, Db, GeneralSettings, Pairing};
use serde::Serialize;
use tauri::{AppHandle, Manager, State};
use tracing_subscriber::{
    fmt::{self, format::Writer, time::FormatTime},
    layer::SubscriberExt,
    reload,
    util::SubscriberInitExt,
    EnvFilter, Registry,
};

use crate::{err, AppState, CmdResult};

// ---------- Registro (log) ----------

/// O arquivo aberto e quanto já tem (para trocar de arquivo quando cresce).
struct LogFile {
    file: fs::File,
    path: PathBuf,
    size: u64,
}

static LOG_FILE: Mutex<Option<LogFile>> = Mutex::new(None);
static RELOAD: OnceLock<reload::Handle<EnvFilter, Registry>> = OnceLock::new();
static DEBUG_ON: AtomicBool = AtomicBool::new(false);

/// No modo de depuração o registro cresce rápido: passou disto, o atual vira
/// `lumen.old.log` e começa outro (no máximo uns 40 MB no disco).
const MAX_LOG: u64 = 20_000_000;

/// Escreve no arquivo de registro, se já estiver aberto.
struct FileWriter;

impl Write for FileWriter {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        if let Ok(mut slot) = LOG_FILE.lock() {
            let full = slot.as_mut().is_some_and(|f| {
                let _ = f.file.write_all(buf);
                f.size += buf.len() as u64;
                f.size > MAX_LOG
            });
            if full {
                // Fecha antes de renomear (o Windows não renomeia arquivo aberto).
                let path = slot.take().map(|f| f.path).unwrap_or_default();
                let _ = fs::rename(&path, path.with_file_name("lumen.old.log"));
                *slot = open_append(&path);
            }
        }
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

fn open_append(path: &Path) -> Option<LogFile> {
    let file = fs::OpenOptions::new().create(true).append(true).open(path).ok()?;
    let size = file.metadata().map(|m| m.len()).unwrap_or(0);
    Some(LogFile { file, path: path.to_path_buf(), size })
}

/// Hora deste computador (não UTC), para bater com o relógio de quem relata o erro.
struct LocalTime;

impl FormatTime for LocalTime {
    fn format_time(&self, w: &mut Writer<'_>) -> std::fmt::Result {
        write!(w, "{}", chrono::Local::now().format("%Y-%m-%d %H:%M:%S%.3f"))
    }
}

/// Liga o registro no terminal e (depois de `open_log_file`) num arquivo.
/// Também anota quando o programa trava (panic), com o caminho no código.
pub fn init_logging() {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    let (filter, handle) = reload::Layer::new(filter);
    let _ = RELOAD.set(handle);
    tracing_subscriber::registry()
        .with(filter)
        .with(fmt::layer().with_timer(LocalTime))
        .with(fmt::layer().with_ansi(false).with_timer(LocalTime).with_thread_names(true).with_writer(|| FileWriter))
        .init();
    let default = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let trace = std::backtrace::Backtrace::force_capture();
        tracing::error!(target: "lumen::falha", "o programa travou: {info}\n{trace}");
        default(info);
    }));
}

pub fn log_dir(app: &AppHandle) -> Option<PathBuf> {
    app.path().app_log_dir().ok()
}

/// Abre `lumen.log` (o anterior, se grande, vira `lumen.old.log`).
pub fn open_log_file(app: &AppHandle) {
    let Some(dir) = log_dir(app) else { return };
    if fs::create_dir_all(&dir).is_err() {
        return;
    }
    let path = dir.join("lumen.log");
    if fs::metadata(&path).is_ok_and(|m| m.len() > 5_000_000) {
        let _ = fs::rename(&path, dir.join("lumen.old.log"));
    }
    match open_append(&path) {
        Some(f) => {
            if let Ok(mut slot) = LOG_FILE.lock() {
                *slot = Some(f);
            }
        }
        None => tracing::warn!("não consegui abrir o arquivo de registro {}", path.display()),
    }
}

/// Aplica o nível escolhido ou o modo de depuração (o `RUST_LOG` do ambiente ganha).
pub fn apply_log(g: &GeneralSettings) {
    let was = DEBUG_ON.swap(g.debug_mode, Ordering::Relaxed);
    if was && !g.debug_mode {
        tracing::info!("modo de depuração desligado");
    }
    if std::env::var_os("RUST_LOG").is_none() {
        if let Some(h) = RELOAD.get() {
            let _ = h.reload(EnvFilter::new(g.log_filter()));
        }
    }
    if !was && g.debug_mode {
        tracing::info!("modo de depuração ligado: anotando tudo (filtro {})", g.log_filter());
    }
}

pub fn debug_on() -> bool {
    DEBUG_ON.load(Ordering::Relaxed)
}

/// Abre uma pasta no gerenciador de arquivos.
pub(crate) fn reveal(dir: &Path) -> CmdResult<()> {
    #[cfg(target_os = "windows")]
    let prog = "explorer";
    #[cfg(target_os = "macos")]
    let prog = "open";
    #[cfg(all(unix, not(target_os = "macos")))]
    let prog = "xdg-open";
    std::process::Command::new(prog).arg(dir).spawn().map_err(err)?;
    Ok(())
}

#[tauri::command]
pub fn open_logs_folder(app: AppHandle) -> CmdResult<()> {
    let dir = log_dir(&app).ok_or("pasta de registro indisponível")?;
    fs::create_dir_all(&dir).map_err(err)?;
    reveal(&dir)
}

#[tauri::command]
pub fn open_media_folder(app: AppHandle) -> CmdResult<()> {
    reveal(&crate::media::media_dir(&app)?)
}

/// Grava um texto escolhido pelo operador (Exportar configurações).
#[tauri::command]
pub fn save_text(path: String, contents: String) -> CmdResult<()> {
    fs::write(path, contents).map_err(err)
}

// ---------- Placas de rede ----------

static IFACE: RwLock<Option<String>> = RwLock::new(None);

/// Endereço escolhido em Desempenho e rede › Interface de rede.
pub fn set_interface(ip: Option<String>) {
    if let Ok(mut i) = IFACE.write() {
        *i = ip;
    }
}

pub fn chosen_interface() -> Option<String> {
    let ip = IFACE.read().ok()?.clone()?;
    // Só vale se a placa ainda tem esse endereço (Wi-Fi trocado, cabo solto).
    interfaces().into_iter().any(|i| i.ip == ip).then_some(ip)
}

#[derive(Serialize)]
pub struct Interface {
    pub name: String,
    pub ip: String,
}

fn interfaces() -> Vec<Interface> {
    let nets = sysinfo::Networks::new_with_refreshed_list();
    let mut list: Vec<Interface> = nets
        .iter()
        .flat_map(|(name, data)| {
            data.ip_networks()
                .iter()
                .filter(|n| n.addr.is_ipv4() && !n.addr.is_loopback())
                .map(move |n| Interface { name: name.clone(), ip: n.addr.to_string() })
        })
        .collect();
    list.sort_by(|a, b| a.name.cmp(&b.name));
    list
}

#[tauri::command]
pub fn network_interfaces() -> Vec<Interface> {
    interfaces()
}

// ---------- Funções dos aparelhos ----------

#[tauri::command]
pub fn set_device_role(app: AppHandle, st: State<AppState>, token: String, role: Option<Role>) -> CmdResult<Pairing> {
    let p = {
        let db = st.engine.db();
        let mut p = Pairing::load(&db).map_err(err)?;
        if !p.set_role(&token, role) {
            return Err("aparelho não encontrado".into());
        }
        p.save(&db).map_err(err)?;
        p
    };
    // O aparelho fica sabendo da função nova na hora.
    crate::settings_changed(&app);
    Ok(p)
}

// ---------- Cópia de segurança ----------

const LAST_BACKUP: &str = "backup.last";

fn default_backup_dir(app: &AppHandle) -> Option<PathBuf> {
    app.path().app_data_dir().ok().map(|d| d.join("backups"))
}

fn backup_dir(app: &AppHandle, g: &GeneralSettings) -> Option<PathBuf> {
    g.backup.dir.as_ref().filter(|d| !d.trim().is_empty()).map(PathBuf::from).or_else(|| default_backup_dir(app))
}

/// Copia a mídia que ainda não está na pasta (cópias seguintes são rápidas).
fn copy_media(from: &Path, to: &Path) -> std::io::Result<u32> {
    fs::create_dir_all(to)?;
    let mut n = 0;
    for e in fs::read_dir(from)?.flatten() {
        let src = e.path();
        if !src.is_file() {
            continue;
        }
        let dst = to.join(e.file_name());
        let same = fs::metadata(&dst).ok().zip(e.metadata().ok()).is_some_and(|(a, b)| a.len() == b.len());
        if !same {
            fs::copy(&src, &dst)?;
            n += 1;
        }
    }
    Ok(n)
}

/// Faz a cópia: "Lumen 2026-12-21 15-30.db" e, se pedido, a mídia em `media/`.
fn make_backup(app: &AppHandle, dir: &Path, include_media: bool) -> Result<PathBuf, String> {
    fs::create_dir_all(dir).map_err(|e| format!("não consegui criar a pasta: {e}"))?;
    let stamp = chrono::Local::now().format("%Y-%m-%d %H-%M-%S");
    let path = dir.join(format!("Lumen {stamp}.db"));
    app.state::<AppState>().engine.db().backup_to(&path).map_err(err)?;
    if include_media {
        let media = crate::media::media_dir(app)?;
        copy_media(&media, &dir.join("media")).map_err(|e| format!("cópia da mídia: {e}"))?;
    }
    Ok(path)
}

/// Cópias deste programa na pasta, da mais nova para a mais velha.
fn backups_in(dir: &Path) -> Vec<PathBuf> {
    let mut list: Vec<PathBuf> = fs::read_dir(dir)
        .map(|r| {
            r.flatten()
                .map(|e| e.path())
                .filter(|p| {
                    let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
                    name.starts_with("Lumen ") && name.ends_with(".db")
                })
                .collect()
        })
        .unwrap_or_default();
    list.sort();
    list.reverse();
    list
}

#[derive(Serialize)]
pub struct BackupInfo {
    /// Pasta das cópias automáticas (a escolhida ou a padrão).
    dir: Option<String>,
    default_dir: Option<String>,
    last_ms: u64,
    /// Cópias que já estão na pasta (nome, tamanho).
    files: Vec<(String, u64)>,
}

#[tauri::command]
pub fn backup_info(app: AppHandle) -> BackupInfo {
    let st = app.state::<AppState>();
    let (g, last_ms) = {
        let db = st.engine.db();
        let last = db.setting(LAST_BACKUP).ok().flatten().and_then(|s| s.parse().ok()).unwrap_or(0);
        (GeneralSettings::load(&db).unwrap_or_default(), last)
    };
    let dir = backup_dir(&app, &g);
    let files = dir
        .as_deref()
        .map(backups_in)
        .unwrap_or_default()
        .into_iter()
        .filter_map(|p| Some((p.file_name()?.to_string_lossy().into_owned(), fs::metadata(&p).ok()?.len())))
        .collect();
    BackupInfo {
        dir: dir.map(|d| d.to_string_lossy().into_owned()),
        default_dir: default_backup_dir(&app).map(|d| d.to_string_lossy().into_owned()),
        last_ms,
        files,
    }
}

/// Faz uma cópia agora na pasta escolhida (ou na das automáticas).
#[tauri::command]
pub async fn backup_now(app: AppHandle, dir: Option<String>, include_media: bool) -> CmdResult<String> {
    tauri::async_runtime::spawn_blocking(move || {
        let g = GeneralSettings::load(&app.state::<AppState>().engine.db()).unwrap_or_default();
        let dir = dir.map(PathBuf::from).or_else(|| backup_dir(&app, &g)).ok_or("escolha uma pasta")?;
        let path = make_backup(&app, &dir, include_media)?;
        let _ = app.state::<AppState>().engine.db().set_setting(LAST_BACKUP, &lumen_core::engine::now_ms().to_string());
        Ok(path.to_string_lossy().into_owned())
    })
    .await
    .map_err(err)?
}

/// Prepara a volta de uma cópia e reinicia o programa (o banco aberto não
/// pode ser trocado com ele em uso). A mídia da pasta `media/` ao lado volta
/// junto.
#[tauri::command]
pub async fn restore_backup(app: AppHandle, path: String) -> CmdResult<()> {
    let path = PathBuf::from(path);
    if !Db::is_lumen_db(&path) {
        return Err("Este arquivo não é uma cópia do Lumen.".into());
    }
    let data = app.path().app_data_dir().map_err(err)?;
    let app2 = app.clone();
    tauri::async_runtime::spawn_blocking(move || -> CmdResult<()> {
        if let Some(media) = path.parent().map(|d| d.join("media")).filter(|d| d.is_dir()) {
            copy_media(&media, &crate::media::media_dir(&app2)?).map_err(err)?;
        }
        fs::copy(&path, data.join("lumen.db.restore")).map_err(err)?;
        Ok(())
    })
    .await
    .map_err(err)??;
    tracing::info!("cópia pronta; reiniciando para restaurar");
    app.restart();
}

/// Ao abrir: se há uma cópia esperando, ela vira o banco (o atual fica
/// guardado como `lumen.db.antes`).
pub fn apply_pending_restore(dir: &Path) {
    let pending = dir.join("lumen.db.restore");
    if !pending.exists() {
        return;
    }
    let db = dir.join("lumen.db");
    for ext in ["", "-wal", "-shm"] {
        let from = dir.join(format!("lumen.db{ext}"));
        if from.exists() {
            let _ = fs::rename(&from, dir.join(format!("lumen.db.antes{ext}")));
        }
    }
    match fs::rename(&pending, &db) {
        Ok(()) => tracing::info!("cópia de segurança restaurada"),
        Err(e) => {
            tracing::error!("não consegui restaurar a cópia: {e}");
            let _ = fs::rename(dir.join("lumen.db.antes"), &db);
        }
    }
}

/// Cópia automática (uma por dia) e limpeza da mídia velha dos celulares.
/// Roda ao abrir e depois a cada seis horas.
pub fn start_housekeeping(app: &AppHandle) {
    let app = app.clone();
    std::thread::Builder::new()
        .name("lumen-manutenção".into())
        .spawn(move || {
            std::thread::sleep(Duration::from_secs(20));
            loop {
                auto_backup(&app);
                expire_phone_media(&app);
                std::thread::sleep(Duration::from_secs(6 * 3600));
            }
        })
        .ok();
}

fn auto_backup(app: &AppHandle) {
    let st = app.state::<AppState>();
    let (g, last) = {
        let db = st.engine.db();
        let last: u64 = db.setting(LAST_BACKUP).ok().flatten().and_then(|s| s.parse().ok()).unwrap_or(0);
        (GeneralSettings::load(&db).unwrap_or_default(), last)
    };
    let now = lumen_core::engine::now_ms();
    if !g.backup.auto || now.saturating_sub(last) < 20 * 3600 * 1000 {
        return;
    }
    let Some(dir) = backup_dir(app, &g) else { return };
    match make_backup(app, &dir, g.backup.include_media) {
        Ok(path) => {
            tracing::info!("cópia automática em {}", path.display());
            let _ = st.engine.db().set_setting(LAST_BACKUP, &now.to_string());
            for old in backups_in(&dir).into_iter().skip(g.backup.keep.max(1) as usize) {
                let _ = fs::remove_file(old);
            }
        }
        Err(e) => tracing::warn!("cópia automática falhou: {e}"),
    }
}

fn expire_phone_media(app: &AppHandle) {
    let st = app.state::<AppState>();
    let s = st.engine.snapshot();
    let mut in_use: std::collections::HashSet<i64> = s.service.items.iter().filter_map(|i| i.media.as_ref().map(|m| m.id)).collect();
    in_use.extend(crate::convert::converting(app));
    in_use.extend([&s.live_media, &s.preview_media, &s.live_audio].into_iter().flatten().map(|m| m.id));
    let gone = {
        let db = st.engine.db();
        let general = GeneralSettings::load(&db).unwrap_or_default();
        // Fotos que são fundo de cena, papel de parede ou fundo do texto também estão em uso.
        let mut files: Vec<String> = s.scene_set.photos().map(str::to_string).collect();
        files.extend([&general.text.bible_background, &general.text.text_background].into_iter().flatten().cloned());
        if let lumen_core::model::Background::Image { file } | lumen_core::model::Background::Video { file, .. } = &s.wallpaper {
            files.push(file.clone());
        }
        in_use.extend(db.list_media(lumen_core::media::MediaFilter::All, "").unwrap_or_default().iter().filter(|m| files.contains(&m.file)).map(|m| m.id));
        let days = general.remote.keep_days;
        lumen_core::media::expire_phone_media(&db, days, lumen_core::engine::now_ms(), &in_use)
    };
    match gone {
        Ok(list) if !list.is_empty() => {
            if let Ok(dir) = crate::media::media_dir(app) {
                for m in &list {
                    crate::media::remove_files(&dir, m);
                }
            }
            tracing::info!("{} arquivo(s) enviados por celular passaram do prazo e saíram da biblioteca", list.len());
            use tauri::Emitter;
            let _ = app.emit("media", ());
        }
        Ok(_) => {}
        Err(e) => tracing::warn!("limpeza da mídia dos celulares: {e}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn restore_swaps_database_and_keeps_old() {
        let dir = std::env::temp_dir().join(format!("lumen-restore-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("lumen.db"), "atual").unwrap();
        fs::write(dir.join("lumen.db-wal"), "wal").unwrap();
        fs::write(dir.join("lumen.db.restore"), "cópia").unwrap();
        apply_pending_restore(&dir);
        assert_eq!(fs::read_to_string(dir.join("lumen.db")).unwrap(), "cópia");
        assert_eq!(fs::read_to_string(dir.join("lumen.db.antes")).unwrap(), "atual");
        assert!(!dir.join("lumen.db-wal").exists(), "o WAL do banco antigo não pode ir junto");
        assert!(!dir.join("lumen.db.restore").exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn media_copy_is_incremental() {
        let base = std::env::temp_dir().join(format!("lumen-media-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let (a, b) = (base.join("a"), base.join("b"));
        fs::create_dir_all(&a).unwrap();
        fs::write(a.join("x.jpg"), "123").unwrap();
        assert_eq!(copy_media(&a, &b).unwrap(), 1);
        assert_eq!(copy_media(&a, &b).unwrap(), 0, "já copiado");
        let _ = fs::remove_dir_all(&base);
    }
}
