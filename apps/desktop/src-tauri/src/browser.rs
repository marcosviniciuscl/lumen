//! Navegador embutido (fonte "Navegador"). O Electron que vai junto do Lumen
//! (`vendor/<sistema>/electron`, posto lá por `scripts/vendor-electron.sh`)
//! roda escondido, sem janela, com `browser/main.js` (vai dentro dele, em
//! `resources/app`). Cada página é desenhada
//! fora da tela e os quadros (sem compressão) chegam por uma conexão TCP local; entram
//! como uma câmera (`pc-web-<id>`), então aparecem nas cenas, no Ao vivo, nos
//! telões e no celular. O mouse nunca aparece: quem mexe na página é a prévia
//! do operador (`browser_input`).
//!
//! O Electron só abre quando alguma página está ligada e fecha com a última.
//! As páginas (nome, endereço, volume) ficam nas configurações, chave
//! `browser_sources`; cookies e logins dos sites, em `<dados>/navegador`.
//!
//! Som como no OBS: a página só toca enquanto está no ar (numa cena no ar ou
//! no telão; `lumen_core::scenes::cameras_on_air`). Fora do ar fica muda. O
//! volume do mixer multiplica o volume dos vídeos da página (`preload.js`).

use std::collections::HashMap;
use std::io::{BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use lumen_core::perf::{PerfSettings, Profile};
use lumen_frames::Raw;
use lumen_server::{watch, Bytes};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tauri::{AppHandle, Emitter, Manager};

use crate::capture::{self, Worker};
use crate::raw::{Feed, Preview};
use crate::{AppState, CmdResult};

const SETTING_KEY: &str = "browser_sources";

/// Uma página salva.
#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct BrowserDef {
    #[serde(default)]
    pub id: String,
    pub name: String,
    pub url: String,
    #[serde(default)]
    pub muted: bool,
    /// Volume do mixer, 0 a 100.
    #[serde(default = "full_volume")]
    pub volume: u8,
}

fn full_volume() -> u8 {
    100
}

/// O que a página aberta está mostrando.
#[derive(Debug, Clone, Serialize, Default)]
pub struct PageState {
    pub url: String,
    pub title: String,
    pub loading: bool,
    pub can_back: bool,
    pub can_forward: bool,
    pub audible: bool,
    /// "Só o vídeo" ligado (vídeo em tela cheia dentro do quadro).
    pub video_only: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct BrowserInfo {
    #[serde(flatten)]
    pub def: BrowserDef,
    /// Id da câmera no estado ao vivo.
    pub camera: String,
    pub on: bool,
    /// No ar agora (só então o som toca).
    pub air: bool,
    pub state: Option<PageState>,
}

#[derive(Debug, Clone, Serialize)]
pub struct BrowserList {
    /// O Electron veio junto deste Lumen.
    pub available: bool,
    pub note: Option<String>,
    pub sources: Vec<BrowserInfo>,
}

struct Page {
    feed: Feed,
    /// Cópias em JPEG, para as prévias.
    copies: watch::Receiver<Bytes>,
    state: PageState,
    air: bool,
}

struct Sidecar {
    child: Child,
    out: Arc<Mutex<TcpStream>>,
}

#[derive(Default)]
struct Inner {
    sidecar: Option<Sidecar>,
    pages: HashMap<String, Page>,
    /// Muda a cada Electron novo (o leitor de um antigo não mexe em nada).
    gen: u64,
    /// Os sons marcados na cena no ar, para saber quando mudam.
    marked: Option<Vec<String>>,
}

#[derive(Default)]
pub struct Browsers(Mutex<Inner>);

/// Sem a proteção do Chromium (o sistema não deixa usá-la, como dentro do
/// AppImage no Ubuntu). Descoberto na primeira vez e lembrado.
static NO_SANDBOX: AtomicBool = AtomicBool::new(false);

fn key(id: &str) -> String {
    format!("web:{id}")
}

fn defs(app: &AppHandle) -> Vec<BrowserDef> {
    let st = app.state::<AppState>();
    let raw = st.engine.db().setting(SETTING_KEY).ok().flatten();
    raw.and_then(|j| serde_json::from_str(&j).ok()).unwrap_or_default()
}

fn save_defs(app: &AppHandle, list: &[BrowserDef]) -> CmdResult<()> {
    let st = app.state::<AppState>();
    let json = serde_json::to_string(list).map_err(crate::err)?;
    let r = st.engine.db().set_setting(SETTING_KEY, &json).map_err(crate::err);
    r
}

/// Onde está o Electron. O `browser/` do repositório vai dentro dele, em
/// `resources/app` (o Electron abre esse app sozinho). No desenvolvimento o
/// Tauri copia os dois para `target/debug` a cada compilação.
fn electron(app: &AppHandle) -> Result<PathBuf, String> {
    let exe = if cfg!(windows) { "electron.exe" } else { "electron" };
    let mut exes = vec![];
    if let Ok(p) = std::env::var("LUMEN_ELECTRON") {
        exes.push(PathBuf::from(p));
    }
    if let Ok(r) = app.path().resource_dir() {
        exes.push(r.join("electron").join(exe));
    }
    let exe = exes.into_iter().find(|p| p.is_file()).ok_or_else(|| {
        "O navegador embutido não veio junto deste Lumen (falta o Electron; quem compila roda scripts/vendor-electron.sh).".to_string()
    })?;
    let app_js = exe.parent().map(|d| d.join("resources").join("app").join("main.js"));
    if !app_js.is_some_and(|p| p.is_file()) {
        return Err("Falta o browser/main.js dentro do Electron (resources/app).".into());
    }
    Ok(exe)
}

/// Tamanho e quadros por segundo das páginas (perfil leve: 720p a 15).
fn frame_opts(app: &AppHandle) -> (u32, u32, u32) {
    let st = app.state::<AppState>();
    let perf = PerfSettings::load(&st.engine.db()).ok().flatten().unwrap_or_default();
    if perf.profile == Profile::Light { (1280, 720, 15) } else { (1920, 1080, 30) }
}

fn read_msg(r: &mut impl Read) -> std::io::Result<(u8, Vec<u8>)> {
    let mut head = [0u8; 5];
    r.read_exact(&mut head)?;
    let len = u32::from_be_bytes([head[0], head[1], head[2], head[3]]) as usize;
    if len == 0 || len > 64 * 1024 * 1024 {
        return Err(std::io::Error::new(std::io::ErrorKind::InvalidData, "mensagem inválida"));
    }
    let mut body = vec![0u8; len - 1];
    r.read_exact(&mut body)?;
    Ok((head[4], body))
}

/// Quadro que o navegador mandou: a partir de `at`, largura e altura (4 bytes cada) e os pixels
/// em BGRA. `None` se o tamanho não bate.
fn raw_frame(body: Vec<u8>, at: usize) -> Option<Raw> {
    let num = |i: usize| Some(u32::from_be_bytes(body.get(i..i + 4)?.try_into().ok()?));
    let (w, h, start) = (num(at)?, num(at + 4)?, at + 8);
    let size = (w as usize).checked_mul(h as usize)?.checked_mul(4)?;
    (size > 0 && body.len() - start == size).then_some(Raw { w, h, stride: w as usize * 4, start, data: body })
}

fn write_msg(w: &mut impl Write, v: &Value) -> std::io::Result<()> {
    let body = serde_json::to_vec(v)?;
    let mut m = Vec::with_capacity(body.len() + 5);
    m.extend_from_slice(&(body.len() as u32 + 1).to_be_bytes());
    m.push(1);
    m.extend_from_slice(&body);
    w.write_all(&m)
}

impl Sidecar {
    fn send(&self, v: Value) {
        if let Ok(mut s) = self.out.lock() {
            if let Err(e) = write_msg(&mut *s, &v) {
                tracing::debug!(target: "lumen::navegador", "não consegui mandar ao navegador: {e}");
            }
        }
    }

    /// Pede para fechar e, se não fechar, encerra.
    fn quit(mut self) {
        self.send(json!({ "op": "quit" }));
        std::thread::spawn(move || {
            let until = Instant::now() + Duration::from_secs(3);
            while Instant::now() < until {
                if let Ok(Some(_)) = self.child.try_wait() {
                    return;
                }
                std::thread::sleep(Duration::from_millis(100));
            }
            let _ = self.child.kill();
            let _ = self.child.wait();
        });
    }
}

/// Aparelho de som escolhido nas configurações, no formato do PulseAudio
/// (`pulse/<nome>` ou `pipewire/<nome>` da libmpv) ou do ALSA.
#[cfg(target_os = "linux")]
fn sound_env(app: &AppHandle, cmd: &mut Command) {
    // Pela saída própria, o som chega a todas as saídas marcadas na tela de Som.
    if crate::sound::browser_sink(app) {
        cmd.env("PULSE_SINK", lumen_render::sound::BROWSER_SINK);
        return;
    }
    let st = app.state::<AppState>();
    let dev = crate::sound::direct(crate::load_general(&st.engine.db())).audio_device.unwrap_or_default();
    if let Some(sink) = dev.strip_prefix("pulse/").or_else(|| dev.strip_prefix("pipewire/")) {
        cmd.env("PULSE_SINK", sink);
    } else if let Some(alsa) = dev.strip_prefix("alsa/") {
        cmd.arg(format!("--alsa-output-device={alsa}"));
    }
}

/// Abre o Electron e espera ele se ligar.
fn spawn(app: &AppHandle) -> Result<(Sidecar, TcpStream), String> {
    let exe = electron(app)?;
    let data = app.path().app_data_dir().map_err(crate::err)?.join("navegador");
    // No Windows quem leva o som às saídas é a linha do som, quando ele aparece.
    #[cfg(windows)]
    crate::sound::browser_sink(app);
    spawn_at(&exe, &data, |_cmd| {
        #[cfg(target_os = "linux")]
        sound_env(app, _cmd);
    })
}

fn spawn_at(exe: &std::path::Path, data: &std::path::Path, extra: impl FnOnce(&mut Command)) -> Result<(Sidecar, TcpStream), String> {
    #[cfg(unix)]
    {
        // Se o pacote perdeu a permissão de executar, tenta devolver.
        use std::os::unix::fs::PermissionsExt;
        if let Ok(m) = std::fs::metadata(exe) {
            if m.permissions().mode() & 0o111 == 0 {
                let _ = std::fs::set_permissions(exe, std::fs::Permissions::from_mode(0o755));
            }
        }
    }
    let listener = TcpListener::bind("127.0.0.1:0").map_err(crate::err)?;
    listener.set_nonblocking(true).map_err(crate::err)?;
    let port = listener.local_addr().map_err(crate::err)?.port();
    let token = uuid::Uuid::new_v4().simple().to_string();
    let mut cmd = Command::new(exe);
    cmd.arg(format!("--lumen-port={port}"))
        .arg(format!("--lumen-token={token}"))
        .arg(format!("--lumen-data={}", data.display()))
        .env_remove("ELECTRON_RUN_AS_NODE")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if NO_SANDBOX.load(Ordering::Relaxed) {
        cmd.arg("--no-sandbox");
    }
    extra(&mut cmd);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // sem janela de console
    }
    tracing::debug!(target: "lumen::navegador", "abrindo {}", exe.display());
    let mut child = cmd.spawn().map_err(|e| format!("não consegui abrir o navegador embutido: {e}"))?;
    let errs = Arc::new(Mutex::new(String::new()));
    if let Some(out) = child.stdout.take() {
        std::thread::spawn(move || log_lines(out, None));
    }
    if let Some(err) = child.stderr.take() {
        let errs = errs.clone();
        std::thread::spawn(move || log_lines(err, Some(errs)));
    }
    let until = Instant::now() + Duration::from_secs(25);
    let mut stream = loop {
        match listener.accept() {
            Ok((s, _)) => break s,
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {}
            Err(e) => return Err(e.to_string()),
        }
        if let Ok(Some(status)) = child.try_wait() {
            std::thread::sleep(Duration::from_millis(100));
            let text = errs.lock().map(|e| e.clone()).unwrap_or_default();
            return Err(if text.contains("sandbox") { "sandbox".into() } else { format!("o navegador embutido fechou ({status}): {}", text.lines().last().unwrap_or("")) });
        }
        if Instant::now() > until {
            let _ = child.kill();
            let _ = child.wait();
            return Err("O navegador embutido não respondeu.".into());
        }
        std::thread::sleep(Duration::from_millis(50));
    };
    let check = (|| -> std::io::Result<bool> {
        stream.set_nonblocking(false)?;
        stream.set_nodelay(true)?;
        stream.set_read_timeout(Some(Duration::from_secs(5)))?;
        let (kind, body) = read_msg(&mut stream)?;
        stream.set_read_timeout(None)?;
        let hello: Value = serde_json::from_slice(&body).unwrap_or_default();
        Ok(kind == 1 && hello["ev"] == "hello" && hello["token"] == token.as_str())
    })();
    if !matches!(check, Ok(true)) {
        let _ = child.kill();
        let _ = child.wait();
        return Err("O navegador embutido não se apresentou direito.".into());
    }
    let out = stream.try_clone().map_err(crate::err)?;
    Ok((Sidecar { child, out: Arc::new(Mutex::new(out)) }, stream))
}

fn log_lines(r: impl Read, keep: Option<Arc<Mutex<String>>>) {
    use std::io::BufRead;
    for line in std::io::BufReader::new(r).lines().map_while(Result::ok) {
        if line.trim().is_empty() {
            continue;
        }
        tracing::debug!(target: "lumen::navegador", "{line}");
        if let Some(k) = &keep {
            if let Ok(mut s) = k.lock() {
                if s.len() < 16 * 1024 {
                    s.push_str(&line);
                    s.push('\n');
                }
            }
        }
    }
}

/// Garante o Electron aberto (abre se preciso, tenta sem a proteção do
/// Chromium se o sistema não deixar usá-la).
fn ensure(app: &AppHandle) -> Result<(), String> {
    if app.state::<Browsers>().0.lock().map(|i| i.sidecar.is_some()).unwrap_or(false) {
        return Ok(());
    }
    let (sc, stream) = match spawn(app) {
        Err(e) if e == "sandbox" && !NO_SANDBOX.load(Ordering::Relaxed) => {
            tracing::debug!(target: "lumen::navegador", "o sistema não deixa usar a proteção do Chromium; abrindo sem ela");
            NO_SANDBOX.store(true, Ordering::Relaxed);
            spawn(app)?
        }
        r => r?,
    };
    let st = app.state::<Browsers>();
    let mut inner = st.0.lock().map_err(crate::err)?;
    if inner.sidecar.is_some() {
        sc.quit();
        return Ok(());
    }
    inner.gen += 1;
    let gen = inner.gen;
    inner.sidecar = Some(sc);
    drop(inner);
    let app = app.clone();
    std::thread::spawn(move || reader(app, stream, gen));
    Ok(())
}

/// Recebe os quadros e os avisos do Electron.
fn reader(app: AppHandle, stream: TcpStream, gen: u64) {
    let mut r = BufReader::with_capacity(1 << 20, stream);
    while let Ok((kind, body)) = read_msg(&mut r) {
        match kind {
            2 => {
                let n = body.first().copied().unwrap_or(0) as usize;
                if body.len() <= n + 1 {
                    continue;
                }
                let id = String::from_utf8_lossy(&body[1..1 + n]).to_string();
                let Some(frame) = raw_frame(body, 1 + n) else { continue };
                if let Ok(inner) = app.state::<Browsers>().0.lock() {
                    if let Some(p) = inner.pages.get(&id) {
                        p.feed.push(Arc::new(frame));
                    }
                }
            }
            1 => {
                let v: Value = serde_json::from_slice(&body).unwrap_or_default();
                let id = v["id"].as_str().unwrap_or_default().to_string();
                match v["ev"].as_str() {
                    Some("state") => {
                        if let Ok(mut inner) = app.state::<Browsers>().0.lock() {
                            if let Some(p) = inner.pages.get_mut(&id) {
                                p.state = PageState {
                                    url: v["url"].as_str().unwrap_or_default().into(),
                                    title: v["title"].as_str().unwrap_or_default().into(),
                                    loading: v["loading"].as_bool().unwrap_or(false),
                                    can_back: v["can_back"].as_bool().unwrap_or(false),
                                    can_forward: v["can_forward"].as_bool().unwrap_or(false),
                                    audible: v["audible"].as_bool().unwrap_or(false),
                                    video_only: v["video_only"].as_bool().unwrap_or(false),
                                };
                            }
                        }
                        emit(&app);
                    }
                    // O cursor da página e as opções do botão direito (`BrowserControl.svelte`).
                    Some("cursor") => drop(app.emit_to("main", "browser-cursor", &v)),
                    Some("menu") => drop(app.emit_to("main", "browser-menu", &v)),
                    Some("error") => {
                        let msg = v["message"].as_str().unwrap_or("erro no navegador").to_string();
                        tracing::debug!(target: "lumen::navegador", "{id}: {msg}");
                        let _ = app.emit("browser-error", json!({ "id": id, "message": msg }));
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }
    // A conexão caiu. Se foi este Electron (e não um que já trocamos), as
    // páginas saem do ar.
    let ids: Vec<String> = {
        let st = app.state::<Browsers>();
        let Ok(mut inner) = st.0.lock() else { return };
        if inner.gen != gen || inner.sidecar.is_none() {
            return;
        }
        if let Some(sc) = inner.sidecar.take() {
            sc.quit();
        }
        inner.pages.drain().map(|(id, _)| id).collect()
    };
    if !ids.is_empty() {
        tracing::debug!(target: "lumen::navegador", "o navegador embutido fechou sozinho");
        let _ = app.emit("browser-error", json!({ "id": "", "message": "O navegador embutido fechou. Ligue a página de novo." }));
    }
    for id in ids {
        capture::remove(&app, &key(&id));
    }
    emit(&app);
}

fn list(app: &AppHandle) -> BrowserList {
    let (available, note) = match electron(app) {
        Ok(_) => (true, None),
        Err(e) => (false, Some(e)),
    };
    let defs = defs(app);
    let st = app.state::<Browsers>();
    let inner = st.0.lock().ok();
    let sources = defs
        .into_iter()
        .map(|d| {
            let page = inner.as_ref().and_then(|i| i.pages.get(&d.id));
            BrowserInfo {
                camera: capture::camera_id(&key(&d.id)),
                on: page.is_some(),
                air: page.is_some_and(|p| p.air),
                state: page.map(|p| p.state.clone()),
                def: d,
            }
        })
        .collect();
    BrowserList { available, note, sources }
}

fn emit(app: &AppHandle) {
    let _ = app.emit("browser", list(app));
}

fn send(app: &AppHandle, v: Value) -> CmdResult<()> {
    let st = app.state::<Browsers>();
    let inner = st.0.lock().map_err(crate::err)?;
    match &inner.sidecar {
        Some(sc) => {
            sc.send(v);
            Ok(())
        }
        None => Err("A página não está ligada.".into()),
    }
}

/// Fecha a página (chamado quando a fonte é desligada).
fn close_page(app: &AppHandle, id: &str) {
    {
        let st = app.state::<Browsers>();
        let Ok(mut inner) = st.0.lock() else { return };
        inner.pages.remove(id);
        if let Some(sc) = &inner.sidecar {
            sc.send(json!({ "op": "close", "id": id }));
        }
        if inner.pages.is_empty() {
            if let Some(sc) = inner.sidecar.take() {
                tracing::debug!(target: "lumen::navegador", "nenhuma página ligada: fechando o navegador embutido");
                sc.quit();
            }
        }
    }
    emit(app);
}

fn open_msg(app: &AppHandle, d: &BrowserDef, air: bool) -> Value {
    let (w, h, fps) = frame_opts(app);
    let (volume, muted) = page_sound(app, d, air);
    json!({ "op": "open", "id": d.id, "url": d.url, "w": w, "h": h, "fps": fps, "volume": volume, "muted": muted })
}

fn audio_msg(app: &AppHandle, d: &BrowserDef, air: bool) -> Value {
    let (volume, muted) = page_sound(app, d, air);
    json!({ "op": "audio", "id": d.id, "volume": volume, "muted": muted })
}

/// O volume (0 a 1) e o mudo da página, com os do canal Navegador da tela de Som.
fn page_sound(app: &AppHandle, d: &BrowserDef, air: bool) -> (f64, bool) {
    let s = crate::load_general(&app.state::<AppState>().engine.db()).sound;
    // Com sons marcados na cena, vale a marca; sem nada marcado, toca a que está no telão.
    let st = app.state::<AppState>().engine.snapshot();
    let heard = match crate::sound::marked(app, &st) {
        Some(m) => m.contains(&format!("web:{}", d.id)),
        None => air,
    };
    (d.volume as f64 * s.browser_volume.min(100) as f64 / 10_000.0, d.muted || s.browser_muted || !heard)
}

/// O canal Navegador da tela de Som mudou.
pub fn mix_changed(app: &AppHandle) {
    let defs = defs(app);
    if let Ok(inner) = app.state::<Browsers>().0.lock() {
        let Some(sc) = &inner.sidecar else { return };
        for (id, p) in &inner.pages {
            if let Some(d) = defs.iter().find(|d| &d.id == id) {
                sc.send(audio_msg(app, d, p.air));
            }
        }
    }
}

/// Câmeras no ar agora (as das cenas no ar e a do telão).
fn on_air(app: &AppHandle, s: &lumen_core::model::LiveState) -> Vec<String> {
    let outs: Vec<String> = if s.buses.is_empty() || !s.scene_set.on {
        vec![]
    } else {
        let st = app.state::<AppState>();
        crate::screens::outputs(&st).into_iter().filter(|o| o.scenes).map(|o| o.id).collect()
    };
    lumen_core::scenes::cameras_on_air(s, &outs)
}

/// Acompanha o estado ao vivo: a página que entra no ar ganha som; a que sai,
/// fica muda (como no OBS).
pub fn start(app: &AppHandle) {
    let mut rx = app.state::<AppState>().engine.subscribe();
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        while rx.changed().await.is_ok() {
            let open = app.state::<Browsers>().0.lock().map(|i| !i.pages.is_empty()).unwrap_or(false);
            if !open {
                continue;
            }
            let s = rx.borrow_and_update().clone();
            follow_air(&app, &s);
        }
    });
}

fn follow_air(app: &AppHandle, s: &lumen_core::model::LiveState) {
    let air = on_air(app, s);
    let defs = defs(app);
    let marked = crate::sound::marked(app, s);
    let mut changed = false;
    let mut remark = false;
    if let Ok(mut inner) = app.state::<Browsers>().0.lock() {
        if inner.marked != marked {
            inner.marked = marked;
            remark = true;
        }
        let mut msgs = vec![];
        for (id, p) in inner.pages.iter_mut() {
            let now = air.contains(&capture::camera_id(&key(id)));
            if now == p.air {
                continue;
            }
            p.air = now;
            changed = true;
            if let Some(d) = defs.iter().find(|d| &d.id == id) {
                tracing::debug!(target: "lumen::navegador", "“{}” {} do ar", d.name, if now { "entrou" } else { "saiu" });
                msgs.push(audio_msg(app, d, now));
            }
        }
        if let Some(sc) = &inner.sidecar {
            for m in msgs {
                sc.send(m);
            }
        }
    }
    // Outra cena marcou outras páginas: o som muda mesmo de quem continuou no ar (ou fora dele).
    if remark {
        mix_changed(app);
    }
    if changed {
        emit(app);
    }
}

#[tauri::command]
pub fn browser_list(app: AppHandle) -> BrowserList {
    list(&app)
}

#[tauri::command]
pub fn browser_save(app: AppHandle, def: BrowserDef) -> CmdResult<BrowserInfo> {
    let mut def = def;
    def.url = def.url.trim().to_string();
    if def.url.is_empty() {
        return Err("Escreva o endereço da página.".into());
    }
    def.name = def.name.trim().to_string();
    if def.name.is_empty() {
        let host = def.url.split("://").last().unwrap_or(&def.url).split('/').next().unwrap_or("").trim_start_matches("www.");
        def.name = if host.is_empty() { "Navegador".into() } else { host.to_string() };
    }
    let mut all = defs(&app);
    if def.id.is_empty() {
        def.id = uuid::Uuid::new_v4().simple().to_string()[..8].to_string();
    }
    let before = all.iter().find(|d| d.id == def.id).cloned();
    match all.iter_mut().find(|d| d.id == def.id) {
        Some(d) => *d = def.clone(),
        None => all.push(def.clone()),
    }
    save_defs(&app, &all)?;
    // Ligada: troca o endereço e o nome sem desligar.
    let on = app.state::<Browsers>().0.lock().map(|i| i.pages.contains_key(&def.id)).unwrap_or(false);
    if on {
        if let Some(b) = &before {
            if b.url != def.url {
                let _ = send(&app, json!({ "op": "nav", "id": def.id, "url": def.url }));
            }
            if b.name != def.name {
                let frames = app.state::<Browsers>().0.lock().ok().and_then(|i| i.pages.get(&def.id).map(|p| p.copies.clone()));
                if let (Some(rx), Some(s)) = (frames, app.state::<AppState>().server.lock().ok().as_ref().and_then(|s| s.as_ref())) {
                    s.add_camera(&capture::camera_id(&key(&def.id)), &def.name, rx);
                }
            }
        }
    }
    emit(&app);
    Ok(list(&app).sources.into_iter().find(|s| s.def.id == def.id).expect("acabou de salvar"))
}

#[tauri::command]
pub fn browser_remove(app: AppHandle, id: String) -> CmdResult<()> {
    capture::forget(&app, &key(&id));
    capture::remove(&app, &key(&id));
    let mut all = defs(&app);
    all.retain(|d| d.id != id);
    save_defs(&app, &all)?;
    emit(&app);
    Ok(())
}

#[tauri::command]
pub async fn browser_set_on(app: AppHandle, id: String, on: bool) -> CmdResult<()> {
    if !on {
        capture::forget(&app, &key(&id));
        capture::remove(&app, &key(&id));
        return Ok(());
    }
    if capture::is_on(&app, &key(&id)) {
        return Ok(());
    }
    let Some(def) = defs(&app).into_iter().find(|d| d.id == id) else {
        capture::forget(&app, &key(&id));
        return Err("Essa página não existe mais.".into());
    };
    let air = on_air(&app, &app.state::<AppState>().engine.snapshot()).contains(&capture::camera_id(&key(&id)));
    let a = app.clone();
    tauri::async_runtime::spawn_blocking(move || ensure(&a)).await.map_err(crate::err)??;
    let light = frame_opts(&app).2 < 30;
    let (feed, rx) = Feed::new(&capture::camera_id(&key(&id)), Preview::new(light));
    {
        let st = app.state::<Browsers>();
        let mut inner = st.0.lock().map_err(crate::err)?;
        inner.pages.insert(id.clone(), Page { feed, copies: rx.clone(), state: PageState { url: def.url.clone(), loading: true, ..Default::default() }, air });
        match &inner.sidecar {
            Some(sc) => sc.send(open_msg(&app, &def, air)),
            None => return Err("O navegador embutido fechou.".into()),
        }
    }
    let stop = {
        let (app, id) = (app.clone(), id.clone());
        Box::new(move || close_page(&app, &id)) as Box<dyn FnOnce() + Send>
    };
    capture::add(&app, key(&id), def.name.clone(), Worker::OnStop(Some(stop)), rx);
    // Fica ligada: volta sozinha ao abrir o Lumen.
    capture::remember(&app, capture::Saved { device: key(&id), name: def.name.clone(), ..Default::default() });
    tracing::debug!(target: "lumen::navegador", "página “{}” ligada: {}", def.name, def.url);
    emit(&app);
    Ok(())
}

/// Volume (0 a 100) e mudo da página (o mixer). Fica salvo.
#[tauri::command]
pub fn browser_audio(app: AppHandle, id: String, volume: Option<u8>, muted: Option<bool>) -> CmdResult<()> {
    let mut all = defs(&app);
    let d = all.iter_mut().find(|d| d.id == id).ok_or("Essa página não existe mais.")?;
    if let Some(v) = volume {
        d.volume = v.min(100);
    }
    if let Some(m) = muted {
        d.muted = m;
    }
    let d = d.clone();
    save_defs(&app, &all)?;
    let air = app.state::<Browsers>().0.lock().ok().and_then(|i| i.pages.get(&id).map(|p| p.air));
    if let Some(air) = air {
        let _ = send(&app, audio_msg(&app, &d, air));
    }
    emit(&app);
    Ok(())
}

/// Navegar (`nav` com `url`), `back`, `forward`, `reload`, `video` (só o
/// vídeo) e `mute` (com `muted`, o mesmo que `browser_audio`).
#[tauri::command]
pub fn browser_control(app: AppHandle, id: String, op: String, url: Option<String>, muted: Option<bool>) -> CmdResult<()> {
    match op.as_str() {
        "nav" => {
            let url = url.map(|u| u.trim().to_string()).filter(|u| !u.is_empty()).ok_or("Escreva o endereço.")?;
            send(&app, json!({ "op": "nav", "id": id, "url": url }))
        }
        "back" | "forward" | "reload" | "video" => send(&app, json!({ "op": op, "id": id })),
        "mute" => browser_audio(app, id, None, Some(muted.unwrap_or(true))),
        _ => Err(format!("comando desconhecido: {op}")),
    }
}

/// Mouse e teclado da prévia (coordenadas de 0 a 1 no quadro).
#[tauri::command]
pub fn browser_input(app: AppHandle, id: String, ev: Value) -> CmdResult<()> {
    send(&app, json!({ "op": "input", "id": id, "ev": ev }))
}

/// As opções do botão direito: `cut`, `copy`, `paste`, `all`, `undo` e `link` (copia `text`).
#[tauri::command]
pub fn browser_edit(app: AppHandle, id: String, what: String, text: Option<String>) -> CmdResult<()> {
    send(&app, json!({ "op": "edit", "id": id, "what": what, "text": text }))
}

/// O aparelho de som mudou: no Linux o Electron só troca ao abrir de novo.
/// As páginas abrem de novo sozinhas (as câmeras continuam as mesmas).
pub fn audio_changed(app: &AppHandle) {
    if !cfg!(target_os = "linux") {
        return;
    }
    let app = app.clone();
    std::thread::spawn(move || {
        let ids: Vec<(String, bool)> = {
            let st = app.state::<Browsers>();
            let Ok(mut inner) = st.0.lock() else { return };
            let Some(sc) = inner.sidecar.take() else { return };
            inner.gen += 1;
            sc.quit();
            inner.pages.iter().map(|(id, p)| (id.clone(), p.air)).collect()
        };
        tracing::debug!(target: "lumen::navegador", "aparelho de som mudou: abrindo o navegador de novo");
        if let Err(e) = ensure(&app) {
            let _ = app.emit("browser-error", json!({ "id": "", "message": e }));
            return;
        }
        let defs = defs(&app);
        let st = app.state::<Browsers>();
        if let Ok(inner) = st.0.lock() {
            if let Some(sc) = &inner.sidecar {
                for (id, air) in &ids {
                    if let Some(d) = defs.iter().find(|d| &d.id == id) {
                        sc.send(open_msg(&app, d, *air));
                    }
                }
            }
        };
    });
}

/// Fecha tudo (ao sair do programa).
pub fn stop_all(app: &AppHandle) {
    if let Ok(mut inner) = app.state::<Browsers>().0.lock() {
        inner.pages.clear();
        if let Some(sc) = inner.sidecar.take() {
            sc.quit();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn messages_round_trip() {
        let mut buf = vec![];
        write_msg(&mut buf, &json!({ "op": "open", "id": "a1" })).unwrap();
        assert_eq!(&buf[..4], &((buf.len() - 4) as u32).to_be_bytes());
        let (kind, body) = read_msg(&mut buf.as_slice()).unwrap();
        assert_eq!(kind, 1);
        let v: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(v["id"], "a1");
    }

    #[test]
    fn reads_an_uncompressed_frame() {
        let mut body = vec![2, b'a', b'b'];
        body.extend([0, 0, 0, 2, 0, 0, 0, 1, 1, 2, 3, 4, 5, 6, 7, 8]);
        let f = raw_frame(body.clone(), 3).unwrap();
        assert_eq!((f.w, f.h, f.pixels()), (2, 1, &[1u8, 2, 3, 4, 5, 6, 7, 8][..]));
        body.pop();
        assert!(raw_frame(body, 3).is_none(), "quadro cortado");
        assert!(raw_frame(vec![1], 1).is_none());
    }

    #[test]
    fn rejects_bad_length() {
        let buf = [0u8, 0, 0, 0, 1];
        assert!(read_msg(&mut buf.as_slice()).is_err());
    }

    /// O Electron de verdade (copiado para `target/debug/electron` pela
    /// compilação): abre uma página e manda os quadros.
    /// `cargo test -p lumen-desktop browser -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn real_electron_sends_frames() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../target/debug/electron");
        let exe = root.join(if cfg!(windows) { "electron.exe" } else { "electron" });
        let data = std::env::temp_dir().join("lumen-teste-navegador");
        let (sc, stream) = spawn_at(&exe, &data, |_| {}).expect("abrir o Electron");
        let page = "data:text/html,<body style='background:%23c00'><h1>Lumen</h1></body>";
        sc.send(json!({ "op": "open", "id": "t1", "url": page, "w": 640, "h": 360, "fps": 30, "muted": true }));
        let mut r = BufReader::new(stream);
        r.get_ref().set_read_timeout(Some(Duration::from_secs(15))).unwrap();
        let mut got = None;
        let until = Instant::now() + Duration::from_secs(15);
        while Instant::now() < until {
            let (kind, body) = read_msg(&mut r).expect("mensagem");
            if kind == 2 {
                let n = body[0] as usize;
                assert_eq!(&body[1..1 + n], b"t1");
                got = Some(body[1 + n..].to_vec());
                break;
            }
            eprintln!("evento: {}", String::from_utf8_lossy(&body));
        }
        sc.quit();
        let f = raw_frame(got.expect("nenhum quadro"), 0).expect("tamanho do quadro");
        // Fundo vermelho: o meio do quadro é vermelho (BGRA).
        let p = &f.pixels()[(f.h as usize * 4 / 5) * f.stride + f.w as usize / 2 * 4..][..4];
        assert!(p[2] > 150 && p[1] < 80 && p[0] < 80, "cor {p:?}");
    }

    #[test]
    fn old_saved_pages_load() {
        let d: Vec<BrowserDef> = serde_json::from_str(r#"[{"id":"x","name":"Live","url":"youtube.com"}]"#).unwrap();
        assert!(!d[0].muted);
        assert_eq!(d[0].volume, 100, "página salva antes do mixer: volume cheio");
    }
}
