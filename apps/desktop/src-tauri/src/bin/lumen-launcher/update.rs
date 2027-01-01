//! Atualização automática (só no Lumen instalado):
//!
//! - procura ao abrir e a cada 6 horas (dá para desligar) ou quando a pessoa
//!   aperta o botão: baixa o `lumen-atualizacao.json` da última versão
//!   publicada no GitHub e a assinatura dele (`.sig`), conferida com a chave
//!   pública que vai dentro do programa (`chave-atualizacao.pub`);
//! - nada grande é baixado sem a pessoa aceitar, e o arquivo baixado é
//!   conferido pelo SHA-256 que veio no JSON assinado;
//! - a versão nova entra quando o Lumen abre de novo (ou em "Reiniciar
//!   agora"): o launcher da versão de agora, que sabidamente funciona, copia o
//!   banco, guarda o programa de agora e abre o novo, de olho. Se o novo não
//!   abrir em 2 minutos (ou cair antes de abrir), volta o programa e os dados
//!   de antes, abre a versão de antes e avisa.
//!
//! HTTPS pela libsoup e assinatura (Ed25519) pela nettle: as duas já vão dentro
//! do AppImage (a WebView usa), nada a mais para baixar.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Child;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::Deserialize;

use crate::install::{self, Installer, Pending, Staged};
use crate::launch::{newer, now_ms, FromLauncher, InboxItem, Level, Update, UpdateState};
use crate::{lock, Ctx};

/// O JSON da última versão publicada (o workflow `Pacotes` gera e assina).
pub const MANIFEST_URL: &str = "https://github.com/marcosviniciuscl/lumen/releases/latest/download/lumen-atualizacao.json";
/// Chave pública das atualizações (`scripts/chave-atualizacao.sh`).
const KEY_FILE: &str = include_str!("../../../chave-atualizacao.pub");
const FIRST_CHECK: Duration = Duration::from_secs(60);
const CHECK_EVERY: Duration = Duration::from_secs(6 * 3600);
/// A versão nova tem esse tempo para abrir a tela, senão volta a anterior.
pub const TRIAL: Duration = Duration::from_secs(120);

#[derive(Clone, Debug, Deserialize)]
pub struct Manifest {
    pub version: String,
    #[serde(default)]
    pub notes: String,
    /// Um arquivo por sistema ("linux-x86_64", "windows-x86_64").
    #[serde(default)]
    pub platforms: HashMap<String, Asset>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Asset {
    pub url: String,
    pub sha256: String,
    pub size: u64,
}

impl Manifest {
    fn asset(&self) -> Option<&Asset> {
        self.platforms.get(&format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH))
    }
}

/// A chave pública: base64 de 32 bytes (Ed25519), primeira linha que não é
/// comentário. Sem chave, o Lumen não procura atualizações.
pub fn parse_key(text: &str) -> Option<[u8; 32]> {
    let line = text.lines().map(str::trim).find(|l| !l.is_empty() && !l.starts_with('#'))?;
    decode_b64(line)?.try_into().ok()
}

fn key() -> Option<[u8; 32]> {
    // Só no desenvolvimento dá para trocar a chave (testes com servidor local).
    if cfg!(debug_assertions) {
        if let Ok(k) = std::env::var("LUMEN_UPDATE_KEY") {
            return parse_key(&k);
        }
    }
    parse_key(KEY_FILE)
}

fn manifest_url() -> String {
    std::env::var("LUMEN_UPDATE_URL").ok().filter(|u| !u.is_empty()).unwrap_or_else(|| MANIFEST_URL.into())
}

/// Confere a assinatura do JSON e o lê.
pub fn verify_manifest(json: &[u8], sig: &str, key: &[u8; 32]) -> Result<Manifest, String> {
    let sig: [u8; 64] = decode_b64(sig.trim()).and_then(|s| s.try_into().ok()).ok_or("A assinatura da atualização veio estragada.")?;
    if !crypto::verify(key, json, &sig)? {
        return Err("A assinatura da atualização não confere: ela não veio do Lumen. Nada foi baixado.".into());
    }
    serde_json::from_slice(json).map_err(|e| format!("A descrição da atualização veio estragada: {e}"))
}

fn fetch_manifest(url: &str, key: &[u8; 32]) -> Result<Manifest, String> {
    let json = net::get(url)?;
    let sig = net::get(&format!("{url}.sig"))?;
    verify_manifest(&json, &String::from_utf8_lossy(&sig), key)
}

// ---------------------------------------------------------------- estado

pub struct Updater {
    state: Mutex<Update>,
    /// O último JSON conferido (o que "Baixar" baixa).
    manifest: Mutex<Option<Manifest>>,
    /// Programa instalado e com chave.
    enabled: bool,
    key: Option<[u8; 32]>,
    url: String,
    /// Procurando ou baixando agora.
    busy: AtomicBool,
    /// Versão já avisada na central (não repete a cada 6 horas).
    announced: Mutex<Option<String>>,
}

impl Updater {
    pub fn new(inst: &Installer) -> Self {
        Self::with(inst, key(), manifest_url(), inst.is_installed_copy())
    }

    pub fn with(inst: &Installer, key: Option<[u8; 32]>, url: String, installed: bool) -> Self {
        let enabled = cfg!(any(target_os = "linux", windows)) && key.is_some() && installed;
        let prefs = inst.load_prefs();
        let mut u = Update { state: if enabled { UpdateState::Idle } else { UpdateState::Off }, auto: !prefs.manual_updates, ..Default::default() };
        if let Some(s) = prefs.staged.filter(|s| enabled && newer(&s.version, &inst.version) && Path::new(&s.file).exists()) {
            u = Update { state: UpdateState::Ready, version: s.version, notes: s.notes, size: s.size, done: s.size, ..u };
        }
        Self { state: Mutex::new(u), manifest: Mutex::new(None), enabled, key, url, busy: AtomicBool::new(false), announced: Mutex::new(None) }
    }

    pub fn enabled(&self) -> bool {
        self.enabled
    }

    pub fn snapshot(&self) -> Update {
        lock(&self.state).clone()
    }

    /// Muda o estado e conta ao Lumen.
    fn set(&self, ctx: &Ctx, f: impl FnOnce(&mut Update)) {
        let update = {
            let mut s = lock(&self.state);
            f(&mut s);
            s.clone()
        };
        ctx.push(&FromLauncher::Update { update });
    }
}

/// Procura versão nova. `manual`: a pessoa apertou o botão (mostra o erro e
/// oferece de novo a versão que ela tinha pulado).
pub fn check(ctx: &Ctx, manual: bool) {
    let up = &ctx.updater;
    let Some(key) = up.key.filter(|_| up.enabled) else {
        up.set(ctx, |_| {});
        return;
    };
    if up.busy.swap(true, Ordering::SeqCst) {
        return;
    }
    let before = up.snapshot();
    up.set(ctx, |u| {
        u.state = UpdateState::Checking;
        u.message.clear();
    });
    let result = fetch_manifest(&up.url, &key);
    let prefs = ctx.installer.load_prefs();
    match result {
        Ok(m) => {
            let staged = prefs.staged.as_ref().filter(|s| s.version == m.version && Path::new(&s.file).exists());
            let skipped = prefs.failed.contains(&m.version) || (!manual && prefs.skipped.contains(&m.version));
            let size = m.asset().map(|a| a.size);
            let fresh = newer(&m.version, &ctx.installer.version) && !skipped && size.is_some();
            up.set(ctx, |u| {
                u.checked_ms = now_ms();
                u.version = m.version.clone();
                u.notes = m.notes.clone();
                u.size = size.unwrap_or(0);
                u.done = 0;
                u.state = if staged.is_some() {
                    u.done = u.size;
                    UpdateState::Ready
                } else if fresh {
                    UpdateState::Available
                } else {
                    UpdateState::Latest
                };
            });
            if fresh && staged.is_none() && !manual && lock(&up.announced).as_deref() != Some(m.version.as_str()) {
                *lock(&up.announced) = Some(m.version.clone());
                let body = "Veja o que mudou e atualize quando quiser, no botão Atualizar no alto da tela.";
                ctx.push(&FromLauncher::Notice { item: InboxItem::new(Level::Info, "update", &format!("Versão {} do Lumen disponível", m.version), body, true) });
            }
            *lock(&up.manifest) = Some(m);
        }
        Err(e) => up.set(ctx, |u| {
            u.checked_ms = now_ms();
            if manual {
                u.state = UpdateState::Failed;
                u.message = e;
            } else {
                // Sem internet na igreja não é problema: fica quieto.
                *u = Update { checked_ms: u.checked_ms, auto: u.auto, ..before };
            }
        }),
    }
    up.busy.store(false, Ordering::SeqCst);
}

/// A pessoa aceitou: baixa em segundo plano (o Lumen continua em uso).
pub fn download(ctx: &Arc<Ctx>) {
    let up = &ctx.updater;
    let Some(m) = lock(&up.manifest).clone() else {
        up.set(ctx, |u| {
            u.state = UpdateState::Failed;
            u.message = "Procure a atualização de novo.".into();
        });
        return;
    };
    if !up.enabled || up.busy.swap(true, Ordering::SeqCst) {
        return;
    }
    let ctx = ctx.clone();
    std::thread::spawn(move || {
        let up = &ctx.updater;
        up.set(&ctx, |u| {
            u.state = UpdateState::Downloading;
            u.done = 0;
            u.message.clear();
        });
        match fetch_file(&ctx, &m) {
            Ok(staged) => {
                let _ = ctx.installer.edit(|p| p.staged = Some(staged));
                up.set(&ctx, |u| {
                    u.state = UpdateState::Ready;
                    u.done = u.size;
                });
            }
            Err(e) => up.set(&ctx, |u| {
                u.state = UpdateState::Failed;
                u.message = e;
            }),
        }
        up.busy.store(false, Ordering::SeqCst);
    });
}

fn fetch_file(ctx: &Ctx, m: &Manifest) -> Result<Staged, String> {
    let asset = m.asset().ok_or("Não há versão nova para este computador.")?;
    let file = ctx.installer.staged_file(&m.version).ok_or("Não achei a pasta pessoal.")?;
    let part = file.with_extension("baixando");
    std::fs::create_dir_all(file.parent().unwrap_or(Path::new("."))).map_err(|e| e.to_string())?;
    // Versões baixadas antes e que não entraram: o espaço volta.
    if let Some(old) = ctx.installer.load_prefs().staged.filter(|s| s.version != m.version) {
        let _ = install::remove_tree(Path::new(&old.file));
    }
    let mut last = Instant::now();
    let sha = net::download(&asset.url, &part, asset.size, &mut |done| {
        if last.elapsed() > Duration::from_millis(300) {
            last = Instant::now();
            ctx.updater.set(ctx, |u| u.done = done);
        }
    });
    let sha = match sha {
        Ok(s) => s,
        Err(e) => {
            let _ = std::fs::remove_file(&part);
            return Err(e);
        }
    };
    if !sha.eq_ignore_ascii_case(asset.sha256.trim()) {
        let _ = std::fs::remove_file(&part);
        return Err("O arquivo baixado veio diferente do publicado (pode ter estragado no caminho). Tente de novo.".into());
    }
    install::make_executable(&part)?;
    std::fs::rename(&part, &file).map_err(|e| format!("Não consegui guardar a versão baixada: {e}"))?;
    // No Windows o que entra é o próprio instalador.
    if cfg!(windows) {
        return Ok(Staged { version: m.version.clone(), file: file.to_string_lossy().into_owned(), size: asset.size, notes: m.notes.clone(), build: None });
    }
    // Já extrai agora (em segundo plano): na hora de trocar é só mudar a pasta de nome.
    let build = install::fingerprint(&file);
    let dir = ctx.installer.staged_dir(&m.version).ok_or(install::NO_HOME)?;
    let extracted = install::extract(&file, &dir);
    let _ = std::fs::remove_file(&file);
    extracted?;
    Ok(Staged { version: m.version.clone(), file: dir.to_string_lossy().into_owned(), size: asset.size, notes: m.notes.clone(), build })
}

/// "Pular esta versão": não avisa mais dela (a procura manual ainda mostra).
pub fn skip(ctx: &Ctx) {
    let v = ctx.updater.snapshot().version;
    if v.is_empty() {
        return;
    }
    let _ = ctx.installer.edit(|p| {
        if !p.skipped.contains(&v) {
            p.skipped.push(v.clone());
        }
        if let Some(s) = p.staged.take_if(|s| s.version == v) {
            let _ = install::remove_tree(Path::new(&s.file));
        }
    });
    ctx.updater.set(ctx, |u| {
        u.state = UpdateState::Idle;
        u.done = 0;
    });
}

/// Liga ou desliga a procura sozinha.
pub fn set_auto(ctx: &Arc<Ctx>, on: bool) {
    let _ = ctx.installer.edit(|p| p.manual_updates = !on);
    ctx.updater.set(ctx, |u| u.auto = on);
    if on {
        let ctx = ctx.clone();
        std::thread::spawn(move || check(&ctx, false));
    }
}

/// Procura um minuto depois de abrir e depois a cada 6 horas.
pub fn auto_loop(ctx: Arc<Ctx>) {
    std::thread::sleep(FIRST_CHECK);
    loop {
        if ctx.updater.snapshot().auto {
            check(&ctx, false);
        }
        std::thread::sleep(CHECK_EVERY);
    }
}

/// O Lumen novo abriu a tela: a atualização deu certo.
pub fn confirm(ctx: &Ctx) {
    if !ctx.trial {
        return;
    }
    let v = ctx.installer.version.clone();
    let Ok(Some(p)) = ctx.installer.edit(|p| p.pending.take_if(|q| q.to == v)) else { return };
    let mut body = p.notes.trim().to_string();
    if body.chars().count() > 400 {
        body = body.chars().take(400).collect::<String>() + "…";
    }
    if body.is_empty() {
        body = "Músicas, cultos e configurações continuam os mesmos.".into();
    }
    ctx.push(&FromLauncher::Notice { item: InboxItem::new(Level::Ok, "update", &format!("Lumen atualizado para a versão {}", p.to), &body, true) });
}

// ---------------------------------------------------------------- trocar de versão

/// Põe no lugar a versão baixada (com o Lumen fechado): copia o banco, guarda
/// o programa de agora como `programa.anterior/` e anota em `pending`.
pub fn apply_staged(inst: &Installer) -> Result<Pending, String> {
    let prefs = inst.load_prefs();
    let staged = prefs.staged.ok_or("Nenhuma versão baixada.")?;
    let from = PathBuf::from(&staged.file);
    let extracted = from.join(install::APP).is_file();
    // Baixada por um launcher antigo: ainda é o AppImage, do tamanho publicado.
    let downloaded = std::fs::metadata(&from).is_ok_and(|m| m.is_file() && m.len() == staged.size);
    if !(extracted || downloaded) || !newer(&staged.version, &inst.version) {
        let _ = inst.edit(|p| p.staged = None);
        let _ = install::remove_tree(&from);
        return Err("A versão baixada sumiu ou não serve mais.".into());
    }
    let fresh = if extracted || cfg!(windows) {
        from
    } else {
        let dir = inst.staged_dir(&staged.version).ok_or(install::NO_HOME)?;
        install::extract(&from, &dir)?;
        let _ = std::fs::remove_file(&from);
        dir
    };
    let backup = install::backup_data(inst.data.as_deref(), &staged.version)?;
    inst.swap_in(&fresh)?;
    let pending =
        Pending { from: inst.version.clone(), to: staged.version.clone(), backup, notes: staged.notes, from_build: prefs.installed_build };
    inst.edit(|p| {
        p.staged = None;
        p.installed_version = Some(pending.to.clone());
        p.installed_build = staged.build.clone();
        p.pending = Some(pending.clone());
    })?;
    Ok(pending)
}

#[derive(Debug, PartialEq)]
pub enum Trial {
    /// Abriu a tela: o launcher dela tirou o `pending`.
    Confirmed,
    /// Fechou sem erro antes de abrir (a pessoa fechou): confirma na próxima.
    Closed,
    Failed(String),
}

/// Abre a versão nova e espera ela abrir de verdade.
pub fn trial(inst: &Installer, program: &Path, pending: &Pending, timeout: Duration) -> Trial {
    let mut child = match install::spawn(program) {
        Ok(c) => c,
        Err(e) => return Trial::Failed(format!("o programa novo nem abriu ({e})")),
    };
    let start = Instant::now();
    loop {
        std::thread::sleep(Duration::from_millis(300));
        if inst.load_prefs().pending.as_ref().map(|p| &p.to) != Some(&pending.to) {
            return Trial::Confirmed;
        }
        match child.try_wait() {
            Ok(Some(st)) if st.success() => return Trial::Closed,
            Ok(Some(st)) => return Trial::Failed(format!("fechou antes de abrir a tela ({st})")),
            Ok(None) => {}
            Err(e) => return Trial::Failed(e.to_string()),
        }
        if start.elapsed() > timeout {
            kill_group(&mut child);
            return Trial::Failed(format!("não abriu a tela em {} segundos", timeout.as_secs()));
        }
    }
}

/// Fecha o programa novo e tudo o que ele abriu (mesmo grupo de processos).
fn kill_group(child: &mut Child) {
    #[cfg(target_os = "linux")]
    {
        let group = child.id() as i32;
        // SAFETY: só manda sinais ao grupo criado em `install::spawn`.
        unsafe { libc::kill(-group, libc::SIGTERM) };
        for _ in 0..30 {
            if let Ok(Some(_)) = child.try_wait() {
                break;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        unsafe { libc::kill(-group, libc::SIGKILL) };
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // O launcher novo e o Lumen que ele abriu, sem janela de console.
        let _ = std::process::Command::new("taskkill").args(["/T", "/F", "/PID", &child.id().to_string()]).creation_flags(0x0800_0000).output();
    }
    let _ = child.kill();
    let _ = child.wait();
}

/// Volta a versão de antes e os dados de antes da troca.
pub fn rollback(inst: &Installer, pending: &Pending, why: &str) -> Result<(), String> {
    let dir = inst.program_dir().ok_or(install::NO_HOME)?;
    let prev = inst.previous_dir().filter(|p| p.join(install::APP).is_file()).ok_or("A versão de antes não está mais guardada.")?;
    let failed = inst.beside("falhou").ok_or(install::NO_HOME)?;
    let _ = install::remove_tree(&failed);
    if dir.exists() {
        install::move_dir(&dir, &failed).map_err(|e| format!("Não consegui tirar a versão nova: {e}"))?;
    }
    if let Err(e) = install::move_dir(&prev, &dir) {
        let _ = install::move_dir(&failed, &dir);
        return Err(format!("Não consegui pôr a versão de antes de volta: {e}"));
    }
    let _ = install::remove_tree(&failed);
    install::restore_data(inst.data.as_deref(), &pending.backup)?;
    inst.edit(|p| {
        p.pending = None;
        p.installed_version = (!pending.from.is_empty()).then(|| pending.from.clone());
        p.installed_build = pending.from_build.clone();
        if !p.failed.contains(&pending.to) {
            p.failed.push(pending.to.clone());
        }
    })?;
    let from = if pending.from.is_empty() { "de antes".to_string() } else { pending.from.clone() };
    let body = format!(
        "O Lumen voltou para a versão {from}, com os dados de antes da atualização. O que houve: {why}. Essa versão não vai ser oferecida de novo."
    );
    inst.note(InboxItem::new(Level::Error, "update", &format!("A versão {} não abriu", pending.to), &body, true));
    Ok(())
}

/// Abre a versão que acabou de entrar e fica de olho até ela abrir; se não
/// abrir, volta tudo e abre a de antes. O launcher de agora para em seguida.
pub fn finish(inst: &Installer, lock: Option<std::fs::File>, pending: &Pending) {
    // O launcher da versão nova precisa da trava para cuidar das atualizações.
    drop(lock);
    let Some(program) = inst.program() else { return };
    let Trial::Failed(why) = trial(inst, &program, pending, TRIAL) else { return };
    match rollback(inst, pending, &why) {
        Ok(()) => {
            let _ = install::spawn(&program);
        }
        Err(e) => inst.note(InboxItem::new(
            Level::Error,
            "update",
            "A atualização deu problema",
            &format!("A versão {} não abriu ({why}) e não deu para voltar a de antes: {e}. Baixe o Lumen de novo.", pending.to),
            true,
        )),
    }
}

/// A versão baixada entra agora: depois disto, este launcher fecha. Em erro, o
/// programa fica como estava.
#[cfg(not(windows))]
pub fn enter(inst: &Installer, lock: &mut Option<std::fs::File>) -> Result<(), String> {
    let pending = apply_staged(inst)?;
    finish(inst, lock.take(), &pending);
    Ok(())
}

/// O argumento da cópia do launcher que troca o programa (a pasta dele vem depois).
#[cfg(windows)]
pub const OUTSIDE: &str = "--atualizar";

/// O Windows não deixa trocar um programa aberto, e este launcher está dentro
/// dele: quem troca é uma cópia, de fora da pasta.
#[cfg(windows)]
pub fn enter(inst: &Installer, lock: &mut Option<std::fs::File>) -> Result<(), String> {
    let (me, dir) = (inst.exe.as_ref().ok_or(install::NO_HOME)?, inst.program_dir().ok_or(install::NO_HOME)?);
    let folder = Installer::updates_dir().ok_or(install::NO_HOME)?;
    let copy = folder.join("lumen-atualizador.exe");
    std::fs::create_dir_all(&folder).and_then(|()| std::fs::copy(me, &copy)).map_err(|e| format!("Não consegui preparar a atualização: {e}"))?;
    // A pasta atual não pode ser a do programa, senão ela fica presa.
    std::process::Command::new(&copy).arg(OUTSIDE).arg(dir).current_dir(&folder).spawn().map_err(|e| format!("Não consegui começar a atualização: {e}"))?;
    lock.take();
    Ok(())
}

/// A cópia: espera o Lumen fechar, troca a versão e fica de olho na nova.
#[cfg(windows)]
pub fn from_outside(dir: &Path) {
    let inst = Installer::new(None, Some(dir.join(install::APP)), crate::launch::user_data(), crate::launch::data_dir(), env!("CARGO_PKG_VERSION"));
    let Some(data) = inst.data.clone() else { return };
    let start = Instant::now();
    let mut lock = install::take_lock(&data);
    while lock.is_none() && start.elapsed() < Duration::from_secs(30) {
        std::thread::sleep(Duration::from_millis(200));
        lock = install::take_lock(&data);
    }
    if lock.is_none() {
        return;
    }
    let setup = inst.load_prefs().staged.map(|s| s.file);
    let done = apply_staged(&inst);
    // Deu certo ou não, o instalador baixado não serve mais (senão tentaria de novo a cada abertura).
    let _ = inst.edit(|p| p.staged = None);
    if let Some(f) = setup {
        let _ = std::fs::remove_file(f);
    }
    match done {
        Ok(p) => finish(&inst, lock, &p),
        Err(e) => {
            inst.note(InboxItem::new(Level::Error, "update", "A atualização não entrou", &e, true));
            drop(lock);
            if let Some(p) = inst.program() {
                let _ = install::spawn(&p);
            }
        }
    }
}

// ---------------------------------------------------------------- base64

fn decode_b64(text: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(text.len() * 3 / 4);
    let (mut acc, mut bits) = (0u32, 0u32);
    for c in text.bytes().filter(|c| !c.is_ascii_whitespace()) {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            b'=' => break,
            _ => return None,
        };
        acc = (acc << 6) | u32::from(v);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
            acc &= (1 << bits) - 1;
        }
    }
    Some(out)
}

// ---------------------------------------------------------------- assinatura

#[cfg(target_os = "linux")]
mod crypto {
    use std::ffi::{c_int, c_void, CStr};
    use std::sync::OnceLock;

    type Verify = unsafe extern "C" fn(*const u8, usize, *const u8, *const u8) -> c_int;
    type Sign = unsafe extern "C" fn(*const u8, *const u8, usize, *const u8, *mut u8);
    type Public = unsafe extern "C" fn(*mut u8, *const u8);

    #[allow(dead_code)]
    struct Lib {
        verify: Verify,
        sign: Sign,
        public: Public,
    }

    /// A libhogweed (nettle) que a libgnutls usa: vai dentro do AppImage.
    fn lib() -> Option<&'static Lib> {
        static LIB: OnceLock<Option<Lib>> = OnceLock::new();
        LIB.get_or_init(|| {
            for name in [c"libhogweed.so.6", c"libhogweed.so"] {
                // SAFETY: nomes fixos; as funções têm a assinatura de eddsa.h.
                unsafe {
                    let h = libc::dlopen(name.as_ptr(), libc::RTLD_NOW | libc::RTLD_LOCAL);
                    if h.is_null() {
                        continue;
                    }
                    let f = |s: &CStr| libc::dlsym(h, s.as_ptr());
                    let (v, s, p) = (f(c"nettle_ed25519_sha512_verify"), f(c"nettle_ed25519_sha512_sign"), f(c"nettle_ed25519_sha512_public_key"));
                    if v.is_null() || s.is_null() || p.is_null() {
                        continue;
                    }
                    return Some(Lib {
                        verify: std::mem::transmute::<*mut c_void, Verify>(v),
                        sign: std::mem::transmute::<*mut c_void, Sign>(s),
                        public: std::mem::transmute::<*mut c_void, Public>(p),
                    });
                }
            }
            None
        })
        .as_ref()
    }

    pub fn verify(key: &[u8; 32], msg: &[u8], sig: &[u8; 64]) -> Result<bool, String> {
        let lib = lib().ok_or("Faltou a biblioteca que confere a assinatura (nettle).")?;
        // SAFETY: tamanhos fixos de Ed25519 (32 e 64 bytes) e a mensagem inteira.
        Ok(unsafe { (lib.verify)(key.as_ptr(), msg.len(), msg.as_ptr(), sig.as_ptr()) } == 1)
    }

    #[cfg(test)]
    pub fn public_key(secret: &[u8; 32]) -> [u8; 32] {
        let mut out = [0u8; 32];
        unsafe { (lib().unwrap().public)(out.as_mut_ptr(), secret.as_ptr()) };
        out
    }

    #[cfg(test)]
    pub fn sign(secret: &[u8; 32], msg: &[u8]) -> [u8; 64] {
        let public = public_key(secret);
        let mut out = [0u8; 64];
        unsafe { (lib().unwrap().sign)(public.as_ptr(), secret.as_ptr(), msg.len(), msg.as_ptr(), out.as_mut_ptr()) };
        out
    }
}

#[cfg(windows)]
mod crypto {
    use ed25519_compact::{PublicKey, Signature};

    pub fn verify(key: &[u8; 32], msg: &[u8], sig: &[u8; 64]) -> Result<bool, String> {
        Ok(PublicKey::new(*key).verify(msg, &Signature::new(*sig)).is_ok())
    }

    #[cfg(test)]
    fn pair(secret: &[u8; 32]) -> ed25519_compact::KeyPair {
        ed25519_compact::KeyPair::from_seed(ed25519_compact::Seed::new(*secret))
    }

    #[cfg(test)]
    pub fn public_key(secret: &[u8; 32]) -> [u8; 32] {
        *pair(secret).pk
    }

    #[cfg(test)]
    pub fn sign(secret: &[u8; 32], msg: &[u8]) -> [u8; 64] {
        *pair(secret).sk.sign(msg, None)
    }
}

#[cfg(not(any(target_os = "linux", windows)))]
mod crypto {
    pub fn verify(_key: &[u8; 32], _msg: &[u8], _sig: &[u8; 64]) -> Result<bool, String> {
        Err("A atualização automática só existe no Linux e no Windows.".into())
    }
}

// ---------------------------------------------------------------- rede

#[cfg(target_os = "linux")]
mod net {
    use std::io::Write;
    use std::path::Path;

    use gtk::glib::translate::IntoGlib;
    use gtk::{gio, glib};
    use gtk::gio::prelude::*;
    use soup::prelude::*;

    /// Certificados do sistema (cada distribuição guarda num lugar): a GnuTLS
    /// que vai no AppImage foi compilada no Ubuntu e só conhece o caminho dele.
    const CA_FILES: &[&str] = &[
        "/etc/ssl/certs/ca-certificates.crt",
        "/etc/pki/tls/certs/ca-bundle.crt",
        "/etc/pki/ca-trust/extracted/pem/tls-ca-bundle.pem",
        "/etc/ssl/ca-bundle.pem",
        "/etc/ssl/cert.pem",
    ];

    fn session() -> soup::Session {
        let s = soup::Session::new();
        s.set_user_agent(concat!("Lumen/", env!("CARGO_PKG_VERSION")));
        s.set_timeout(60);
        if let Some(ca) = CA_FILES.iter().find(|p| Path::new(p).is_file()) {
            if let Ok(db) = gio::TlsFileDatabase::new(ca) {
                s.set_tls_database(Some(&db));
            }
        }
        s
    }

    fn friendly(e: &glib::Error) -> String {
        if e.matches(gio::ResolverError::NotFound) || e.matches(gio::IOErrorEnum::NetworkUnreachable) || e.matches(gio::IOErrorEnum::HostUnreachable) {
            return "Sem internet: não deu para falar com o GitHub.".into();
        }
        if e.matches(gio::IOErrorEnum::TimedOut) {
            return "A internet está lenta demais: o GitHub não respondeu.".into();
        }
        format!("Não deu para baixar: {}", e.message())
    }

    fn status(msg: &soup::Message) -> Result<(), String> {
        let st = msg.status();
        if st == soup::Status::Ok {
            return Ok(());
        }
        let code = st.into_glib();
        let reason = msg.reason_phrase().map(|r| r.to_string()).unwrap_or_default();
        Err(if code == 404 { "Nenhuma versão publicada ainda (404).".into() } else { format!("O servidor respondeu {code} {reason}.") })
    }

    /// Arquivo pequeno (o JSON e a assinatura).
    pub fn get(url: &str) -> Result<Vec<u8>, String> {
        let s = session();
        let msg = soup::Message::new("GET", url).map_err(|_| format!("Endereço inválido: {url}"))?;
        let bytes = s.send_and_read(&msg, gio::Cancellable::NONE).map_err(|e| friendly(&e))?;
        status(&msg)?;
        Ok(bytes.to_vec())
    }

    /// Baixa para `dest`, contando o progresso. Devolve o SHA-256 (hex).
    pub fn download(url: &str, dest: &Path, size: u64, progress: &mut dyn FnMut(u64)) -> Result<String, String> {
        let s = session();
        let msg = soup::Message::new("GET", url).map_err(|_| format!("Endereço inválido: {url}"))?;
        let stream = s.send(&msg, gio::Cancellable::NONE).map_err(|e| friendly(&e))?;
        status(&msg)?;
        let mut f = std::fs::File::create(dest).map_err(|e| format!("Não consegui gravar a versão nova: {e}"))?;
        let mut sum = glib::Checksum::new(glib::ChecksumType::Sha256).ok_or("SHA-256 indisponível.")?;
        let mut buf = vec![0u8; 256 * 1024];
        let mut done = 0u64;
        loop {
            let n = stream.read(&mut buf[..], gio::Cancellable::NONE).map_err(|e| friendly(&e))?;
            if n == 0 {
                break;
            }
            f.write_all(&buf[..n]).map_err(|e| format!("Não consegui gravar a versão nova (disco cheio?): {e}"))?;
            sum.update(&buf[..n]);
            done += n as u64;
            if size > 0 && done > size {
                return Err("O arquivo veio maior que o publicado.".into());
            }
            progress(done);
        }
        f.sync_all().map_err(|e| e.to_string())?;
        if size > 0 && done != size {
            return Err(format!("O download parou no meio ({} de {} MB). Tente de novo.", done / 1_000_000, size / 1_000_000));
        }
        progress(done);
        sum.string().ok_or_else(|| "SHA-256 indisponível.".into())
    }
}

/// HTTPS pelo próprio Windows (WinHTTP), com os certificados e o proxy dele.
#[cfg(windows)]
mod net {
    use std::ffi::c_void;
    use std::io::Write;
    use std::path::Path;

    use sha2::{Digest, Sha256};
    use windows::core::{w, HSTRING, PCWSTR};
    use windows::Win32::Networking::WinHttp::*;

    /// Fecha o que o WinHTTP abriu.
    struct Handle(*mut c_void);

    impl Handle {
        fn new(h: *mut c_void) -> Result<Self, String> {
            if h.is_null() { Err(friendly(&windows::core::Error::from_win32())) } else { Ok(Self(h)) }
        }
    }

    impl Drop for Handle {
        fn drop(&mut self) {
            // SAFETY: aberto pelo WinHTTP e fechado só aqui.
            let _ = unsafe { WinHttpCloseHandle(self.0) };
        }
    }

    fn friendly(e: &windows::core::Error) -> String {
        // O código do Windows vem nos 16 bits de baixo.
        match e.code().0 as u32 & 0xffff {
            ERROR_WINHTTP_NAME_NOT_RESOLVED | ERROR_WINHTTP_CANNOT_CONNECT => "Sem internet: não deu para falar com o GitHub.".into(),
            ERROR_WINHTTP_TIMEOUT => "A internet está lenta demais: o GitHub não respondeu.".into(),
            ERROR_WINHTTP_SECURE_FAILURE => "A conexão segura com o GitHub falhou (confira a data do computador).".into(),
            _ => format!("Não deu para baixar: {}", e.message()),
        }
    }

    /// (seguro, servidor, porta, caminho)
    pub(super) fn split(url: &str) -> Option<(bool, &str, u16, &str)> {
        let (scheme, rest) = url.split_once("://")?;
        let secure = match scheme {
            "https" => true,
            "http" => false,
            _ => return None,
        };
        let at = rest.find('/').unwrap_or(rest.len());
        let (host, path) = rest.split_at(at);
        let (host, port) = match host.split_once(':') {
            Some((h, p)) => (h, p.parse().ok()?),
            None => (host, if secure { 443 } else { 80 }),
        };
        (!host.is_empty()).then_some((secure, host, port, if path.is_empty() { "/" } else { path }))
    }

    /// Pede o endereço e entrega a resposta aos pedaços.
    fn fetch(url: &str, each: &mut dyn FnMut(&[u8]) -> Result<(), String>) -> Result<(), String> {
        let (secure, host, port, path) = split(url).ok_or_else(|| format!("Endereço inválido: {url}"))?;
        // SAFETY: cada texto vive até o fim da chamada, e os tamanhos são os dos nossos blocos. Os
        // três ficam abertos até o fim, na ordem certa de fechar (o pedido, a conexão, a sessão).
        unsafe {
            let agent = HSTRING::from(concat!("Lumen/", env!("CARGO_PKG_VERSION")));
            let session = Handle::new(WinHttpOpen(&agent, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, PCWSTR::null(), PCWSTR::null(), 0))?;
            WinHttpSetTimeouts(session.0, 30_000, 30_000, 60_000, 60_000).map_err(|e| friendly(&e))?;
            let server = Handle::new(WinHttpConnect(session.0, &HSTRING::from(host), port, 0))?;
            let flags = if secure { WINHTTP_FLAG_SECURE } else { WINHTTP_OPEN_REQUEST_FLAGS(0) };
            let request = Handle::new(WinHttpOpenRequest(server.0, w!("GET"), &HSTRING::from(path), PCWSTR::null(), PCWSTR::null(), std::ptr::null(), flags))?;
            WinHttpSendRequest(request.0, None, None, 0, 0, 0).map_err(|e| friendly(&e))?;
            WinHttpReceiveResponse(request.0, std::ptr::null_mut()).map_err(|e| friendly(&e))?;

            let (mut code, mut size) = (0u32, 4u32);
            WinHttpQueryHeaders(
                request.0,
                WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
                PCWSTR::null(),
                Some((&raw mut code).cast()),
                &mut size,
                std::ptr::null_mut(),
            )
            .map_err(|e| friendly(&e))?;
            match code {
                200 => {}
                404 => return Err("Nenhuma versão publicada ainda (404).".into()),
                c => return Err(format!("O servidor respondeu {c}.")),
            }
            let mut buf = vec![0u8; 256 * 1024];
            loop {
                let mut n = 0u32;
                WinHttpReadData(request.0, buf.as_mut_ptr().cast(), buf.len() as u32, &mut n).map_err(|e| friendly(&e))?;
                if n == 0 {
                    return Ok(());
                }
                each(&buf[..n as usize])?;
            }
        }
    }

    /// Arquivo pequeno (o JSON e a assinatura).
    pub fn get(url: &str) -> Result<Vec<u8>, String> {
        let mut out = vec![];
        fetch(url, &mut |b| {
            out.extend_from_slice(b);
            Ok(())
        })?;
        Ok(out)
    }

    /// Baixa para `dest`, contando o progresso. Devolve o SHA-256 (hex).
    pub fn download(url: &str, dest: &Path, size: u64, progress: &mut dyn FnMut(u64)) -> Result<String, String> {
        let mut f = std::fs::File::create(dest).map_err(|e| format!("Não consegui gravar a versão nova: {e}"))?;
        let (mut sum, mut done) = (Sha256::new(), 0u64);
        fetch(url, &mut |b| {
            f.write_all(b).map_err(|e| format!("Não consegui gravar a versão nova (disco cheio?): {e}"))?;
            sum.update(b);
            done += b.len() as u64;
            if size > 0 && done > size {
                return Err("O arquivo veio maior que o publicado.".into());
            }
            progress(done);
            Ok(())
        })?;
        f.sync_all().map_err(|e| e.to_string())?;
        if size > 0 && done != size {
            return Err(format!("O download parou no meio ({} de {} MB). Tente de novo.", done / 1_000_000, size / 1_000_000));
        }
        Ok(sum.finalize().iter().map(|b| format!("{b:02x}")).collect())
    }
}

#[cfg(not(any(target_os = "linux", windows)))]
mod net {
    use std::path::Path;

    pub fn get(_url: &str) -> Result<Vec<u8>, String> {
        Err("A atualização automática só existe no Linux e no Windows.".into())
    }

    pub fn download(_url: &str, _dest: &Path, _size: u64, _progress: &mut dyn FnMut(u64)) -> Result<String, String> {
        Err("A atualização automática só existe no Linux e no Windows.".into())
    }
}

#[cfg(all(test, any(target_os = "linux", windows)))]
mod tests {
    use super::*;
    use std::fs;
    use std::io::{BufRead, BufReader, Write};
    use std::net::TcpListener;

    const SECRET: [u8; 32] = [7; 32];

    fn hex(s: &str) -> Vec<u8> {
        (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect()
    }

    fn b64(bytes: &[u8]) -> String {
        const T: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut out = String::new();
        for c in bytes.chunks(3) {
            let n = (u32::from(c[0]) << 16) | (u32::from(*c.get(1).unwrap_or(&0)) << 8) | u32::from(*c.get(2).unwrap_or(&0));
            for i in 0..4 {
                out.push(if i <= c.len() { T[(n >> (18 - 6 * i) & 63) as usize] as char } else { '=' });
            }
        }
        out
    }

    #[test]
    fn checks_ed25519_like_the_rfc() {
        // RFC 8032, teste 1 (mensagem vazia).
        let public: [u8; 32] = hex("d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a").try_into().unwrap();
        let sig: [u8; 64] = hex("e5564300c360ac729086e2cc806e828a84877f1eb8e5d974d873e065224901555fb8821590a33bacc61e39701cf9b46bd25bf5f0595bbe24655141438e7a100b")
            .try_into()
            .unwrap();
        assert!(crypto::verify(&public, b"", &sig).unwrap());
        assert!(!crypto::verify(&public, b"x", &sig).unwrap());
        let secret: [u8; 32] = hex("9d61b19deffd5a60ba844af492ec2cc44449c5697b326919703bac031cae7f60").try_into().unwrap();
        assert_eq!(crypto::public_key(&secret), public);
    }

    #[test]
    fn accepts_what_openssl_signs() {
        // O workflow assina com `openssl pkeyutl -sign -rawin` (scripts/assinar-atualizacao.sh).
        let public = parse_key("59FPahkwNatJXYfJMSlox3AWOBzHyJ9suFJO1SCHKk4=").unwrap();
        let sig: [u8; 64] = decode_b64("sekAzH4mC5G5/ECCgPR7Cgc9FsX5nPUYpzQgF7jRtmtVtZVr68R/VdUGvSi1cnQt1JMXq8mwyQemxtyJLAYuDw==").unwrap().try_into().unwrap();
        assert!(crypto::verify(&public, b"Lumen 0.2.0", &sig).unwrap());
        assert!(!crypto::verify(&public, b"Lumen 0.2.1", &sig).unwrap());
    }

    #[test]
    fn the_key_inside_the_program_is_valid() {
        // Sem ela o Lumen não procura atualizações: não pode sumir nem estragar.
        assert!(parse_key(KEY_FILE).is_some(), "chave-atualizacao.pub sem uma chave Ed25519 válida");
    }

    #[test]
    fn reads_the_key_file() {
        assert_eq!(parse_key("# comentário\n\n"), None, "sem chave, sem atualização");
        let k = [3u8; 32];
        assert_eq!(parse_key(&format!("# chave\n{}\n", b64(&k))), Some(k));
        assert_eq!(parse_key("AAAA"), None, "tamanho errado");
        assert_eq!(decode_b64(&b64(b"Lumen 1.0")).unwrap(), b"Lumen 1.0");
    }

    fn manifest(version: &str, url: &str, data: &[u8]) -> Vec<u8> {
        #[cfg(target_os = "linux")]
        let sum = gtk::glib::compute_checksum_for_data(gtk::glib::ChecksumType::Sha256, data).unwrap();
        #[cfg(windows)]
        let sum: String = sha2::Digest::finalize(<sha2::Sha256 as sha2::Digest>::new_with_prefix(data)).iter().map(|b| format!("{b:02x}")).collect();
        let platform = format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH);
        format!(
            r#"{{"version":"{version}","notes":"Novidades da {version}","platforms":{{"{platform}":{{"url":"{url}","sha256":"{}","size":{}}}}}}}"#,
            sum,
            data.len()
        )
        .into_bytes()
    }

    #[test]
    fn only_trusts_a_signed_manifest() {
        let public = crypto::public_key(&SECRET);
        let json = manifest("0.2.0", "http://x/a", b"programa");
        let sig = b64(&crypto::sign(&SECRET, &json));
        let m = verify_manifest(&json, &sig, &public).unwrap();
        assert_eq!(m.version, "0.2.0");
        assert_eq!(m.asset().unwrap().size, 8);
        let mut forged = json.clone();
        forged[14] = b'9';
        assert!(verify_manifest(&forged, &sig, &public).unwrap_err().contains("não confere"));
        assert!(verify_manifest(&json, &sig, &crypto::public_key(&[8; 32])).is_err(), "outra chave");
    }

    /// Servidor HTTP mínimo: responde cada caminho com o que estiver no mapa.
    fn listen() -> (TcpListener, String) {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", l.local_addr().unwrap());
        (l, url)
    }

    fn start(l: TcpListener, files: HashMap<String, Vec<u8>>) {
        std::thread::spawn(move || {
            for s in l.incoming().flatten() {
                let mut r = BufReader::new(s.try_clone().unwrap());
                let mut first = String::new();
                if r.read_line(&mut first).is_err() {
                    continue;
                }
                loop {
                    let mut h = String::new();
                    if r.read_line(&mut h).unwrap_or(0) == 0 || h == "\r\n" {
                        break;
                    }
                }
                let path = first.split(' ').nth(1).unwrap_or("/").to_string();
                let mut s = s;
                match files.get(&path) {
                    Some(b) => {
                        let _ = write!(s, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", b.len());
                        let _ = s.write_all(b);
                    }
                    None => {
                        let _ = write!(s, "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
                    }
                }
                let _ = s.flush();
            }
        });
    }

    fn serve(files: HashMap<String, Vec<u8>>) -> String {
        let (l, url) = listen();
        start(l, files);
        url
    }

    fn ctx(root: &Path, url: &str, installed: bool) -> Arc<Ctx> {
        let dir = root.join("share/lumen/programa");
        install::tests::file(&dir.join("AppRun"), b"#!/bin/sh\nexit 0\n");
        install::tests::file(&dir.join("versao"), b"v1");
        let inst = install::tests::running_installed(root, "0.1.0");
        let updater = Updater::with(&inst, Some(crypto::public_key(&SECRET)), format!("{url}/lumen-atualizacao.json"), installed);
        Arc::new(Ctx::new(inst, updater, false))
    }

    #[cfg(unix)]
    #[test]
    fn finds_downloads_and_checks_the_new_version() {
        let root = tempfile::tempdir().unwrap();
        // Um "AppImage" de mentira, que sabe se extrair.
        let fake = install::tests::appimage(&root.path().join("fonte.AppImage"), "v2");
        let program = fs::read(&fake).unwrap();
        // O endereço do arquivo vai no JSON: o servidor sobe antes.
        let (l, url) = listen();
        let json = manifest("0.2.0", &format!("{url}/Lumen_0.2.0.AppImage"), &program);
        let mut files = HashMap::new();
        files.insert("/lumen-atualizacao.json.sig".into(), b64(&crypto::sign(&SECRET, &json)).into_bytes());
        files.insert("/lumen-atualizacao.json".into(), json);
        files.insert("/Lumen_0.2.0.AppImage".into(), program.clone());
        start(l, files);

        let c = ctx(root.path(), &url, true);
        check(&c, true);
        let u = c.updater.snapshot();
        assert_eq!((u.state, u.version.as_str(), u.size), (UpdateState::Available, "0.2.0", program.len() as u64), "{u:?}");
        assert_eq!(u.notes, "Novidades da 0.2.0");

        download(&c);
        let t = Instant::now();
        while c.updater.snapshot().state != UpdateState::Ready {
            assert!(t.elapsed() < Duration::from_secs(10), "{:?}", c.updater.snapshot());
            std::thread::sleep(Duration::from_millis(50));
        }
        let staged = c.installer.load_prefs().staged.unwrap();
        assert_eq!(install::tests::tag(Path::new(&staged.file)), "v2", "já extraída");
        assert!(!c.installer.staged_file("0.2.0").unwrap().exists(), "o AppImage baixado sai");
        assert_eq!(staged.build, install::fingerprint(&fake));
        assert_eq!(staged.version, "0.2.0");

        // Ao abrir de novo: entra a nova, a de agora fica guardada.
        fs::create_dir_all(root.path().join("data")).unwrap();
        fs::write(root.path().join("data/lumen.db"), b"banco").unwrap();
        let p = apply_staged(&c.installer).unwrap();
        assert_eq!(install::tests::tag(&c.installer.program_dir().unwrap()), "v2");
        assert_eq!(install::tests::tag(&c.installer.previous_dir().unwrap()), "v1");
        assert_eq!((p.from.as_str(), p.to.as_str()), ("0.1.0", "0.2.0"));
        let prefs = c.installer.load_prefs();
        assert_eq!((prefs.staged, prefs.installed_build), (None, install::fingerprint(&fake)));
    }

    #[test]
    fn forged_or_missing_update_is_not_offered() {
        let root = tempfile::tempdir().unwrap();
        let mut files = HashMap::new();
        let json = manifest("0.2.0", "http://127.0.0.1:1/x", b"p");
        files.insert("/lumen-atualizacao.json.sig".into(), b64(&crypto::sign(&[9; 32], &json)).into_bytes());
        files.insert("/lumen-atualizacao.json".into(), json);
        let url = serve(files);
        let c = ctx(root.path(), &url, true);
        check(&c, true);
        let u = c.updater.snapshot();
        assert_eq!(u.state, UpdateState::Failed);
        assert!(u.message.contains("não confere"), "{}", u.message);
        // Procura sozinha sem sucesso: fica quieta.
        check(&c, false);
        assert_ne!(c.updater.snapshot().state, UpdateState::Available);

        let c = ctx(root.path(), &serve(HashMap::new()), true);
        check(&c, true);
        assert!(c.updater.snapshot().message.contains("404"), "{:?}", c.updater.snapshot());

        let off = ctx(root.path(), &url, false);
        assert_eq!(off.updater.snapshot().state, UpdateState::Off, "arquivo solto não se atualiza");
    }

    #[test]
    fn skipped_and_failed_versions() {
        let root = tempfile::tempdir().unwrap();
        let mut files = HashMap::new();
        let json = manifest("0.2.0", "http://127.0.0.1:1/x", b"p");
        files.insert("/lumen-atualizacao.json.sig".into(), b64(&crypto::sign(&SECRET, &json)).into_bytes());
        files.insert("/lumen-atualizacao.json".into(), json);
        let c = ctx(root.path(), &serve(files), true);
        check(&c, false);
        skip(&c);
        check(&c, false);
        assert_eq!(c.updater.snapshot().state, UpdateState::Latest, "pulada: não avisa sozinho");
        check(&c, true);
        assert_eq!(c.updater.snapshot().state, UpdateState::Available, "procura manual mostra de novo");
        c.installer.edit(|p| p.failed.push("0.2.0".into())).unwrap();
        check(&c, true);
        assert_eq!(c.updater.snapshot().state, UpdateState::Latest, "a que não abriu, nunca mais");
    }

    /// Um "Lumen instalado" no Windows: o launcher é um programa do sistema que fecha com erro.
    #[cfg(windows)]
    fn on_windows(root: &Path) -> (Installer, PathBuf) {
        let dir = root.join("Lumen");
        fill(&dir, "v1");
        fs::create_dir_all(root.join("data")).unwrap();
        fs::write(root.join("data/lumen.db"), b"banco de antes").unwrap();
        (Installer::new(None, Some(dir.join(install::APP)), Some(root.join("share")), Some(root.join("data")), "0.1.0"), dir)
    }

    #[cfg(windows)]
    fn fill(dir: &Path, tag: &str) {
        fs::create_dir_all(dir).unwrap();
        fs::copy(r"C:\Windows\System32\where.exe", dir.join(install::APP)).unwrap();
        fs::write(dir.join("uninstall.exe"), b"").unwrap();
        fs::write(dir.join("versao"), tag).unwrap();
    }

    #[cfg(windows)]
    #[test]
    fn on_windows_the_installer_is_downloaded_and_checked() {
        let root = tempfile::tempdir().unwrap();
        let (inst, _) = on_windows(root.path());
        assert!(inst.is_installed_copy());
        let (l, url) = listen();
        let json = manifest("99.0.0", &format!("{url}/setup.exe"), b"instalador");
        let mut files = HashMap::new();
        files.insert("/a.json.sig".into(), b64(&crypto::sign(&SECRET, &json)).into_bytes());
        files.insert("/a.json".into(), json);
        files.insert("/setup.exe".into(), b"instalador".to_vec());
        start(l, files);
        let updater = Updater::with(&inst, Some(crypto::public_key(&SECRET)), format!("{url}/a.json"), true);
        let c = Arc::new(Ctx::new(inst, updater, false));
        check(&c, true);
        assert_eq!(c.updater.snapshot().state, UpdateState::Available, "{:?}", c.updater.snapshot());
        let m = lock(&c.updater.manifest).clone().unwrap();
        let s = fetch_file(&c, &m).unwrap();
        assert_eq!(fs::read(&s.file).unwrap(), b"instalador");
        fs::remove_file(&s.file).unwrap();
    }

    #[cfg(windows)]
    #[test]
    fn on_windows_a_version_that_does_not_open_goes_back() {
        let root = tempfile::tempdir().unwrap();
        let (inst, dir) = on_windows(root.path());
        // O instalador que falha: fica a de agora.
        assert!(inst.swap_with(|_| Err("sem espaço".into())).is_err());
        assert!(inst.swap_with(|d| fs::create_dir_all(d).map_err(|e| e.to_string())).is_err(), "terminou sem o programa");
        assert_eq!(fs::read_to_string(dir.join("versao")).unwrap(), "v1");

        let backup = install::backup_data(inst.data.as_deref(), "0.2.0").unwrap();
        inst.swap_with(|d| {
            fill(d, "v2");
            Ok(())
        })
        .unwrap();
        assert_eq!(fs::read_to_string(dir.join("versao")).unwrap(), "v2");
        fs::write(root.path().join("data/lumen.db"), b"mexido pela nova").unwrap();
        let p = Pending { from: "0.1.0".into(), to: "0.2.0".into(), backup, notes: String::new(), from_build: None };
        inst.edit(|q| q.pending = Some(p.clone())).unwrap();
        let Trial::Failed(why) = trial(&inst, &inst.program().unwrap(), &p, Duration::from_secs(20)) else { panic!("devia falhar") };
        rollback(&inst, &p, &why).unwrap();
        assert_eq!(fs::read_to_string(dir.join("versao")).unwrap(), "v1");
        assert_eq!(fs::read(root.path().join("data/lumen.db")).unwrap(), b"banco de antes");
        assert!(!inst.previous_dir().unwrap().exists() && !inst.beside("falhou").unwrap().exists());
    }

    #[cfg(windows)]
    #[test]
    fn splits_the_address() {
        assert_eq!(net::split("https://github.com/a/b?c=1"), Some((true, "github.com", 443, "/a/b?c=1")));
        assert_eq!(net::split("http://127.0.0.1:81"), Some((false, "127.0.0.1", 81, "/")));
        assert_eq!(net::split("ftp://x"), None);
    }

    #[cfg(unix)]
    fn staged(root: &Path, script: &str) -> (Installer, PathBuf) {
        let program = install::tests::file(&root.join("share/lumen/programa/AppRun"), b"#!/bin/sh\nexit 0\n");
        install::make_executable(&program).unwrap();
        let inst = install::tests::running_installed(root, "0.1.0");
        // A versão nova, já extraída (o AppRun de mentira faz `script`).
        let dir = inst.staged_dir("0.2.0").unwrap();
        let app = install::tests::file(&dir.join("AppRun"), format!("#!/bin/sh\n{script}\n").as_bytes());
        install::make_executable(&app).unwrap();
        fs::create_dir_all(root.join("data")).unwrap();
        fs::write(root.join("data/lumen.db"), b"banco de antes").unwrap();
        let s = Staged { version: "0.2.0".into(), file: dir.to_string_lossy().into(), size: 1, notes: String::new(), build: Some("b2".into()) };
        inst.edit(|p| {
            p.staged = Some(s);
            p.installed_build = Some("b1".into());
        })
        .unwrap();
        (inst, program)
    }

    #[cfg(unix)]
    #[test]
    fn version_downloaded_by_an_old_launcher_is_extracted_when_it_goes_in() {
        let root = tempfile::tempdir().unwrap();
        let (inst, _) = staged(root.path(), "exit 0");
        let file = install::tests::appimage(&inst.staged_file("0.2.0").unwrap(), "v2");
        let size = fs::metadata(&file).unwrap().len();
        inst.edit(|p| p.staged = Some(Staged { version: "0.2.0".into(), file: file.to_string_lossy().into(), size, notes: String::new(), build: None })).unwrap();
        apply_staged(&inst).unwrap();
        assert_eq!(install::tests::tag(&inst.program_dir().unwrap()), "v2");
        assert!(!file.exists());
    }

    #[cfg(unix)]
    #[test]
    fn new_version_that_opens_stays() {
        let root = tempfile::tempdir().unwrap();
        // A versão nova "abre a tela": o launcher dela tira o pending.
        let prefs = root.path().join("data/launcher.json");
        let (inst, program) = staged(root.path(), &format!("echo '{{\"installed_version\":\"0.2.0\"}}' > '{}'\nsleep 5", prefs.display()));
        let p = apply_staged(&inst).unwrap();
        assert_eq!(trial(&inst, &program, &p, Duration::from_secs(10)), Trial::Confirmed);
        assert!(fs::read_to_string(&program).unwrap().contains("installed_version"), "a nova ficou");
    }

    #[cfg(unix)]
    #[test]
    fn new_version_that_crashes_goes_back() {
        let root = tempfile::tempdir().unwrap();
        let (inst, program) = staged(root.path(), "echo mexi > \"$0.db\"\nexit 3");
        let p = apply_staged(&inst).unwrap();
        fs::write(root.path().join("data/lumen.db"), b"banco migrado pela nova").unwrap();
        let Trial::Failed(why) = trial(&inst, &program, &p, Duration::from_secs(10)) else { panic!() };
        rollback(&inst, &p, &why).unwrap();
        assert_eq!(fs::read(&program).unwrap(), b"#!/bin/sh\nexit 0\n", "a de antes voltou");
        assert!(!root.path().join("share/lumen/programa.falhou").exists() && !inst.previous_dir().unwrap().exists());
        assert_eq!(fs::read(root.path().join("data/lumen.db")).unwrap(), b"banco de antes");
        let prefs = inst.load_prefs();
        assert_eq!((prefs.pending, prefs.installed_version.as_deref()), (None, Some("0.1.0")));
        assert_eq!(prefs.installed_build.as_deref(), Some("b1"), "de que arquivo veio a de antes");
        assert_eq!(prefs.failed, vec!["0.2.0".to_string()]);
        let notes = crate::launch::take_inbox(&root.path().join("data"));
        assert_eq!(notes[0].title, "A versão 0.2.0 não abriu");
        assert!(notes[0].toast && notes[0].body.contains("voltou para a versão 0.1.0"), "{}", notes[0].body);
    }

    #[cfg(unix)]
    #[test]
    fn new_version_that_never_opens_is_closed_and_goes_back() {
        let root = tempfile::tempdir().unwrap();
        let (inst, program) = staged(root.path(), "sleep 30");
        let p = apply_staged(&inst).unwrap();
        let t = Instant::now();
        assert!(matches!(trial(&inst, &program, &p, Duration::from_secs(1)), Trial::Failed(w) if w.contains("não abriu a tela")));
        assert!(t.elapsed() < Duration::from_secs(8), "fechou o programa travado");
        rollback(&inst, &p, "teste").unwrap();
        assert_eq!(fs::read(&program).unwrap(), b"#!/bin/sh\nexit 0\n");
    }
}
