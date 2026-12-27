//! Tela inteira ou uma janela deste computador como fonte. Entra como mais
//! uma câmera (`pc-tela-…`, `pc-janela-…`): aparece nas cenas, no Ao vivo, nos
//! telões e no celular sem nada a mais. Não usa programa de fora: no Linux
//! (X11) lê a imagem direto do servidor gráfico; no Windows, pelo GDI. O cursor
//! do mouse nunca aparece.
//!
//! Custo: transformar cada quadro em JPEG é a parte cara. Por isso só se
//! codifica quando a imagem muda (uma página parada quase não gasta nada), em
//! dois núcleos, em 1280×720 (1920×1080 só no perfil completo) e, no perfil
//! leve, a 15 quadros por segundo.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};

use lumen_core::perf::{PerfSettings, Profile};
use lumen_server::{watch, Bytes};
use serde::Serialize;
use tauri::{AppHandle, Manager};

use crate::capture::{self, Worker};
use crate::{AppState, CmdResult};
pub use lumen_frames::Image;

pub enum GrabError {
    /// A janela fechou: a fonte acaba.
    Gone,
    /// Ainda não dá (janela minimizada). Tenta de novo.
    NotReady(String),
    Failed(String),
}

pub trait Grabber: Send {
    fn grab(&mut self) -> Result<Image<'_>, GrabError>;
}

/// Uma tela ou janela que dá para capturar.
#[derive(Debug, Clone, Default)]
pub struct Found {
    /// `tela:<n>` ou `janela:<id do sistema>` (o id da janela muda quando o
    /// programa abre de novo; por isso a fonte guarda `app` e `title`).
    pub key: String,
    pub window: bool,
    pub name: String,
    pub detail: String,
    /// Janela: o programa (classe no Linux, nome do .exe no Windows).
    pub app: String,
    /// Janela: o título inteiro.
    pub title: String,
    pub minimized: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct ScreenSource {
    pub key: String,
    /// `screen` ou `window`.
    pub kind: &'static str,
    pub name: String,
    pub detail: String,
    /// Id da câmera no estado ao vivo.
    pub id: String,
    pub on: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct ScreenSources {
    pub list: Vec<ScreenSource>,
    /// Por que não dá para capturar aqui (Wayland, por exemplo).
    pub note: Option<String>,
}

#[tauri::command]
pub async fn screen_sources(app: AppHandle) -> ScreenSources {
    let found = tauri::async_runtime::spawn_blocking(|| match sys::unsupported() {
        Some(note) => Err(note),
        None => sys::list(),
    })
    .await
    .unwrap_or_else(|e| Err(e.to_string()));
    let running = running(&app);
    let saved = capture::saved(&app);
    match found {
        Ok(found) => ScreenSources {
            list: found
                .into_iter()
                .map(|f| {
                    // O id que a fonte tem (ou terá, ao ligar).
                    let device = match running.get(&f.key) {
                        Some(d) => d.clone(),
                        None if f.window => window_device(&saved, |d| capture::is_on(&app, d), &f.app, &f.title),
                        None => f.key.clone(),
                    };
                    ScreenSource {
                        id: capture::camera_id(&device),
                        on: if f.window { running.contains_key(&f.key) } else { capture::is_on(&app, &device) },
                        kind: if f.window { "window" } else { "screen" },
                        key: f.key,
                        name: f.name,
                        detail: f.detail,
                    }
                })
                .collect(),
            note: None,
        },
        Err(note) => ScreenSources { list: vec![], note: Some(note) },
    }
}

/// Miniatura de uma tela ou janela (JPEG pequeno), para escolher na lista.
#[tauri::command]
pub async fn screen_thumb(key: String) -> CmdResult<tauri::ipc::Response> {
    let jpg = tauri::async_runtime::spawn_blocking(move || -> Result<Vec<u8>, String> {
        let mut g = sys::open(&key)?;
        let img = match g.grab() {
            Ok(img) => img,
            Err(GrabError::Gone) => return Err("A janela fechou.".into()),
            Err(GrabError::NotReady(e) | GrabError::Failed(e)) => return Err(e),
        };
        let (rgb, w, h) = lumen_frames::to_rgb(&img, 384, 216);
        Ok(lumen_frames::encode_jpeg(&rgb, w, h))
    })
    .await
    .map_err(crate::err)??;
    Ok(tauri::ipc::Response::new(jpg))
}

/// Liga (`key` da lista: `tela:<n>` ou `janela:<id do sistema>`) ou desliga
/// (`key` pode ser também o `device` da fonte, `janela:<nome>`). Ligada, fica
/// guardada e volta ao abrir o Lumen.
#[tauri::command]
pub async fn set_screen_source(app: AppHandle, key: String, name: String, on: bool) -> CmdResult<()> {
    if !on {
        let device = running(&app).get(&key).cloned().unwrap_or(key);
        capture::forget(&app, &device);
        capture::remove(&app, &device);
        return Ok(());
    }
    let a = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        if running(&a).contains_key(&key) {
            return Ok(());
        }
        let saved = if key.starts_with("tela:") {
            capture::Saved { device: key.clone(), name: name.clone(), ..Default::default() }
        } else {
            let found = sys::list()?;
            let f = found.iter().find(|f| f.key == key).ok_or("Essa janela fechou. Atualize a lista.")?;
            let device = window_device(&capture::saved(&a), |d| capture::is_on(&a, d), &f.app, &f.title);
            capture::Saved { device, name: name.clone(), app: f.app.clone(), title: f.title.clone(), ..Default::default() }
        };
        start(&a, &key, &saved.device, &name)?;
        capture::remember(&a, saved);
        Ok(())
    })
    .await
    .map_err(crate::err)?
}

/// Janelas capturadas agora: id do sistema → `device` da fonte.
static WINDOWS: Mutex<Vec<(String, String)>> = Mutex::new(Vec::new());

fn running(app: &AppHandle) -> std::collections::HashMap<String, String> {
    let mut w = WINDOWS.lock().unwrap_or_else(|e| e.into_inner());
    w.retain(|(_, device)| capture::is_on(app, device));
    w.iter().cloned().collect()
}

/// Começa a capturar `key` como a fonte `device` (espera o primeiro quadro:
/// assim o erro, como janela minimizada, aparece na hora).
fn start(app: &AppHandle, key: &str, device: &str, name: &str) -> Result<(), String> {
    if capture::is_on(app, device) {
        return Ok(());
    }
    let (fps, max_w, max_h) = {
        let st = app.state::<AppState>();
        let perf = PerfSettings::load(&st.engine.db()).ok().flatten().unwrap_or_default();
        // 1080p custa uns 50 ms de processador por quadro que muda; 720p, menos
        // da metade. Só o perfil completo vai a 1080p.
        match perf.profile {
            Profile::Light => (15, 1280, 720),
            Profile::Full => (30, 1920, 1080),
            _ => (30, 1280, 720),
        }
    };
    let grabber = sys::open(key)?;
    let stop = Arc::new(AtomicBool::new(false));
    let (tx, rx) = watch::channel(Bytes::new());
    let (first_tx, first_rx) = mpsc::channel();
    let gone = {
        let (app, device) = (app.clone(), device.to_string());
        // A janela fechou: a fonte sai do ar, mas continua guardada (volta
        // quando o programa abrir de novo; `watch_saved`).
        move || capture::remove(&app, &device)
    };
    run(grabber, Opts { fps, max_w, max_h }, tx, stop.clone(), first_tx, gone);
    match first_rx.recv_timeout(Duration::from_secs(5)) {
        Ok(Ok(())) => {}
        Ok(Err(e)) => {
            stop.store(true, Ordering::Relaxed);
            return Err(e);
        }
        Err(_) => {
            stop.store(true, Ordering::Relaxed);
            return Err("A tela não mandou imagem.".into());
        }
    }
    tracing::debug!(target: "lumen::camera", "capturando “{name}” ({key} → {device}) a {fps} qps");
    if key.starts_with("janela:") {
        WINDOWS.lock().unwrap_or_else(|e| e.into_inner()).push((key.to_string(), device.to_string()));
    }
    capture::add(app, device.to_string(), name.to_string(), Worker::Thread(stop), rx);
    Ok(())
}

/// Nome curto e seguro para o id da fonte (vira parte do id da câmera).
fn slug(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars().flat_map(|c| c.to_lowercase()) {
        if c.is_ascii_alphanumeric() {
            out.push(c);
        } else if !out.ends_with('-') {
            out.push('-');
        }
    }
    let out: String = out.trim_matches('-').chars().take(40).collect();
    out.trim_end_matches('-').to_string()
}

/// `device` da janela: o de uma fonte guardada do mesmo programa e título;
/// senão o de uma do mesmo programa que não está capturando agora (o
/// programa abriu de novo, talvez com outro título); senão um novo
/// (`janela:<programa>`, `janela:<programa>-2`…). Assim as cenas que usam a
/// janela continuam funcionando depois de fechar e abrir o programa.
fn window_device(saved: &[capture::Saved], on: impl Fn(&str) -> bool, app: &str, title: &str) -> String {
    let wins = || saved.iter().filter(|s| s.device.starts_with("janela:"));
    if let Some(s) = wins().find(|s| s.app.eq_ignore_ascii_case(app) && s.title == title) {
        return s.device.clone();
    }
    if !app.is_empty() {
        if let Some(s) = wins().find(|s| s.app.eq_ignore_ascii_case(app) && !on(&s.device)) {
            return s.device.clone();
        }
    }
    let base = format!("janela:{}", if slug(app).is_empty() { "janela".to_string() } else { slug(app) });
    let used = |d: &str| on(d) || saved.iter().any(|s| s.device == d);
    let mut device = base.clone();
    let mut n = 2;
    while used(&device) {
        device = format!("{base}-{n}");
        n += 1;
    }
    device
}

/// A janela de uma fonte guardada, entre as abertas: o mesmo programa e o
/// mesmo título; senão a única do programa; senão a primeira do programa
/// que não esteja minimizada (como o OBS). `taken`: janelas já capturadas.
fn find_window<'a>(found: &'a [Found], s: &capture::Saved, taken: &[String]) -> Option<&'a Found> {
    let free: Vec<&Found> = found.iter().filter(|f| f.window && !taken.contains(&f.key)).collect();
    if let Some(f) = free.iter().find(|f| f.title == s.title && (s.app.is_empty() || f.app.eq_ignore_ascii_case(&s.app))) {
        return Some(f);
    }
    if s.app.is_empty() {
        return None;
    }
    let same: Vec<&&Found> = free.iter().filter(|f| f.app.eq_ignore_ascii_case(&s.app)).collect();
    same.iter().find(|f| !f.minimized).or(same.first()).map(|f| **f)
}

/// Fio que religa as telas e janelas guardadas: ao abrir o Lumen e, a cada
/// 3 s, a janela cujo programa fechou e abriu de novo. Só trabalha quando há
/// fonte guardada desligada.
pub fn watch_saved(app: &AppHandle) {
    let app = app.clone();
    let spawned = std::thread::Builder::new().name("religar-telas".into()).spawn(move || {
        let mut errors: std::collections::HashMap<String, String> = Default::default();
        loop {
            let pending: Vec<capture::Saved> = capture::saved(&app)
                .into_iter()
                .filter(|s| (s.device.starts_with("tela:") || s.device.starts_with("janela:")) && !capture::is_on(&app, &s.device))
                .collect();
            if !pending.is_empty() && sys::unsupported().is_none() {
                if let Ok(found) = sys::list() {
                    for s in pending {
                        let f = if s.device.starts_with("tela:") {
                            found.iter().find(|f| !f.window && f.key == s.device)
                        } else {
                            let taken: Vec<String> = running(&app).into_keys().collect();
                            find_window(&found, &s, &taken)
                        };
                        let Some(f) = f else { continue };
                        match start(&app, &f.key, &s.device, &s.name) {
                            Ok(()) => {
                                errors.remove(&s.device);
                                tracing::debug!(target: "lumen::camera", "“{}” voltou", s.name);
                                // O título de agora acha melhor a janela da próxima vez.
                                if f.window && f.title != s.title {
                                    capture::remember(&app, capture::Saved { title: f.title.clone(), ..s });
                                }
                            }
                            Err(e) => {
                                // Anota só quando o erro muda (janela minimizada tenta de novo).
                                if errors.get(&s.device) != Some(&e) {
                                    tracing::debug!(target: "lumen::camera", "“{}” ainda não voltou: {e}", s.name);
                                    errors.insert(s.device.clone(), e);
                                }
                            }
                        }
                    }
                }
            }
            std::thread::sleep(Duration::from_secs(3));
        }
    });
    if let Err(e) = spawned {
        tracing::warn!("religar telas: {e}");
    }
}

struct Opts {
    fps: u32,
    max_w: u32,
    max_h: u32,
}

struct Job {
    seq: u64,
    rgb: Vec<u8>,
    w: u32,
    h: u32,
}

/// Captura num fio e codifica em outros dois. Para quando `stop` liga ou a
/// janela fecha (aí chama `gone`).
fn run(
    mut grab: Box<dyn Grabber>,
    opts: Opts,
    tx: watch::Sender<Bytes>,
    stop: Arc<AtomicBool>,
    first: mpsc::Sender<Result<(), String>>,
    gone: impl FnOnce() + Send + 'static,
) {
    let tx = Arc::new(tx);
    let last = Arc::new(AtomicU64::new(0));
    let (jobs, rx) = mpsc::sync_channel::<Job>(0);
    let rx = Arc::new(Mutex::new(rx));
    for _ in 0..2 {
        let (rx, tx, last) = (rx.clone(), tx.clone(), last.clone());
        std::thread::spawn(move || loop {
            let job = match rx.lock().map(|r| r.recv()) {
                Ok(Ok(j)) => j,
                _ => break,
            };
            let jpg = Bytes::from(lumen_frames::encode_jpeg(&job.rgb, job.w, job.h));
            // Um quadro mais novo pode ter ficado pronto antes: este fica.
            if last.fetch_max(job.seq, Ordering::Relaxed) < job.seq {
                tx.send_replace(jpg);
            }
        });
    }
    std::thread::spawn(move || {
        let tick = Duration::from_secs_f64(1.0 / opts.fps.max(1) as f64);
        let mut first = Some(first);
        let mut prev: Vec<u8> = vec![];
        let mut prev_size = (0, 0);
        let mut sent = Instant::now() - Duration::from_secs(10);
        let mut seq = 0u64;
        let mut ended = false;
        while !stop.load(Ordering::Relaxed) {
            let t0 = Instant::now();
            match grab.grab() {
                Ok(img) => {
                    let size = (img.w, img.h);
                    let bytes = &img.data[..img.stride * img.h as usize];
                    // Imagem igual à anterior: não codifica (a cada 2 s manda
                    // de novo, por garantia).
                    let same = size == prev_size && prev.as_slice() == bytes;
                    if !same || sent.elapsed() > Duration::from_secs(2) {
                        if !same {
                            prev.clear();
                            prev.extend_from_slice(bytes);
                            prev_size = size;
                        }
                        let (rgb, w, h) = lumen_frames::to_rgb(&img, opts.max_w, opts.max_h);
                        seq += 1;
                        let job = Job { seq, rgb, w, h };
                        if first.is_some() {
                            // O primeiro sai daqui mesmo, para avisar quem ligou.
                            tx.send_replace(Bytes::from(lumen_frames::encode_jpeg(&job.rgb, w, h)));
                            last.store(seq, Ordering::Relaxed);
                            let _ = first.take().map(|f| f.send(Ok(())));
                            sent = Instant::now();
                        } else if jobs.try_send(job).is_ok() {
                            sent = Instant::now();
                        }
                        // Os dois ocupados: este quadro é pulado.
                    }
                }
                Err(GrabError::Gone) => {
                    let _ = first.take().map(|f| f.send(Err("A janela foi fechada.".into())));
                    ended = true;
                    break;
                }
                Err(GrabError::NotReady(why)) => {
                    if let Some(f) = first.take() {
                        let _ = f.send(Err(why));
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(300));
                }
                Err(GrabError::Failed(e)) => {
                    tracing::debug!(target: "lumen::camera", "captura falhou: {e}");
                    if let Some(f) = first.take() {
                        let _ = f.send(Err(format!("Não consegui capturar: {e}")));
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(500));
                }
            }
            if let Some(rest) = tick.checked_sub(t0.elapsed()) {
                std::thread::sleep(rest);
            }
        }
        drop(jobs);
        if ended {
            tracing::debug!(target: "lumen::camera", "a janela capturada fechou");
            gone();
        }
    });
}

/// Título curto para a lista e para o nome da fonte.
fn short(title: &str) -> String {
    let t = title.trim();
    if t.chars().count() > 60 {
        format!("{}…", t.chars().take(59).collect::<String>())
    } else {
        t.to_string()
    }
}

#[cfg(target_os = "linux")]
mod sys {
    //! X11: imagem pela extensão MIT-SHM (memória compartilhada) quando dá,
    //! senão pelo pedido comum. Janelas: o Composite guarda a imagem mesmo
    //! coberta por outra janela.
    use super::{short, Found, GrabError, Grabber, Image};
    use x11rb::connection::{Connection, RequestConnection};
    use x11rb::errors::ReplyError;
    use x11rb::protocol::composite::{self, ConnectionExt as _};
    use x11rb::protocol::randr::{self, ConnectionExt as _};
    use x11rb::protocol::shm::{self, ConnectionExt as _};
    use x11rb::protocol::xproto::{AtomEnum, ConnectionExt as _, ImageFormat, MapState, Window};
    use x11rb::protocol::ErrorKind;
    use x11rb::rust_connection::RustConnection;

    pub fn unsupported() -> Option<String> {
        let wayland = std::env::var("XDG_SESSION_TYPE").map(|s| s == "wayland").unwrap_or(false)
            || (std::env::var_os("WAYLAND_DISPLAY").is_some() && std::env::var_os("DISPLAY").is_none());
        if wayland {
            return Some(
                "Neste computador a área de trabalho usa o Wayland, que ainda não deixa o Lumen capturar a tela. \
                 Para usar agora: saia da sessão e, na tela de entrada, escolha “GNOME no Xorg”."
                    .into(),
            );
        }
        if std::env::var_os("DISPLAY").is_none() {
            return Some("Não achei a área de trabalho (variável DISPLAY).".into());
        }
        None
    }

    fn connect() -> Result<(RustConnection, Window), String> {
        let (conn, n) = x11rb::connect(None).map_err(|e| format!("não consegui falar com o X11: {e}"))?;
        let root = conn.setup().roots[n].root;
        Ok((conn, root))
    }

    fn atom(conn: &RustConnection, name: &str) -> u32 {
        conn.intern_atom(false, name.as_bytes()).ok().and_then(|c| c.reply().ok()).map(|r| r.atom).unwrap_or(0)
    }

    fn prop(conn: &RustConnection, win: Window, name: u32, ty: impl Into<u32>) -> Option<x11rb::protocol::xproto::GetPropertyReply> {
        conn.get_property(false, win, name, ty, 0, 4096).ok()?.reply().ok().filter(|r| r.format != 0)
    }

    fn title(conn: &RustConnection, win: Window, net_name: u32, utf8: u32) -> String {
        if let Some(r) = prop(conn, win, net_name, utf8) {
            let t = String::from_utf8_lossy(&r.value).to_string();
            if !t.trim().is_empty() {
                return t;
            }
        }
        prop(conn, win, AtomEnum::WM_NAME.into(), AtomEnum::STRING)
            .map(|r| r.value.iter().map(|&b| b as char).collect())
            .unwrap_or_default()
    }

    pub fn list() -> Result<Vec<Found>, String> {
        let (conn, root) = connect()?;
        let mut out = vec![];
        // Telas (monitores).
        let mons = conn
            .extension_information(randr::X11_EXTENSION_NAME)
            .ok()
            .flatten()
            .and_then(|_| conn.randr_query_version(1, 5).ok()?.reply().ok())
            .and_then(|_| conn.randr_get_monitors(root, true).ok()?.reply().ok())
            .map(|r| r.monitors)
            .unwrap_or_default();
        if mons.is_empty() {
            let s = &conn.setup().roots[0];
            out.push(Found {
                key: "tela:0".into(),
                name: "Tela inteira".into(),
                detail: format!("{}×{}", s.width_in_pixels, s.height_in_pixels),
                ..Found::default()
            });
        }
        for (i, m) in mons.iter().enumerate() {
            let port = conn.get_atom_name(m.name).ok().and_then(|c| c.reply().ok()).map(|r| String::from_utf8_lossy(&r.name).to_string());
            out.push(Found {
                key: format!("tela:{i}"),
                name: format!("Tela {}", i + 1),
                detail: format!(
                    "{}×{}{}{}",
                    m.width,
                    m.height,
                    port.map(|p| format!(" · {p}")).unwrap_or_default(),
                    if m.primary { " · principal" } else { "" }
                ),
                ..Found::default()
            });
        }
        // Janelas, na ordem do gerenciador de janelas.
        let (client_list, net_name, utf8, pid_atom, wtype, dock, desktop, state, hidden) = (
            atom(&conn, "_NET_CLIENT_LIST"),
            atom(&conn, "_NET_WM_NAME"),
            atom(&conn, "UTF8_STRING"),
            atom(&conn, "_NET_WM_PID"),
            atom(&conn, "_NET_WM_WINDOW_TYPE"),
            atom(&conn, "_NET_WM_WINDOW_TYPE_DOCK"),
            atom(&conn, "_NET_WM_WINDOW_TYPE_DESKTOP"),
            atom(&conn, "_NET_WM_STATE"),
            atom(&conn, "_NET_WM_STATE_HIDDEN"),
        );
        let me = std::process::id();
        let wins: Vec<u32> = prop(&conn, root, client_list, AtomEnum::WINDOW)
            .and_then(|r| r.value32().map(|v| v.collect()))
            .unwrap_or_default();
        for w in wins {
            // As janelas do próprio Lumen ficam de fora (daria espelho infinito).
            let pid = prop(&conn, w, pid_atom, AtomEnum::CARDINAL).and_then(|r| r.value32().and_then(|mut v| v.next()));
            if pid == Some(me) {
                continue;
            }
            let types: Vec<u32> = prop(&conn, w, wtype, AtomEnum::ATOM).and_then(|r| r.value32().map(|v| v.collect())).unwrap_or_default();
            if types.contains(&dock) || types.contains(&desktop) {
                continue;
            }
            let t = title(&conn, w, net_name, utf8);
            if t.trim().is_empty() {
                continue;
            }
            let class = prop(&conn, w, AtomEnum::WM_CLASS.into(), AtomEnum::STRING)
                .map(|r| r.value.split(|&b| b == 0).rfind(|s| !s.is_empty()).map(|s| String::from_utf8_lossy(s).to_string()).unwrap_or_default())
                .unwrap_or_default();
            let states: Vec<u32> = prop(&conn, w, state, AtomEnum::ATOM).and_then(|r| r.value32().map(|v| v.collect())).unwrap_or_default();
            let mapped = conn.get_window_attributes(w).ok().and_then(|c| c.reply().ok()).map(|a| a.map_state == MapState::VIEWABLE).unwrap_or(false);
            let minimized = states.contains(&hidden) || !mapped;
            let mut detail = class.clone();
            if minimized {
                detail = if detail.is_empty() { "minimizada".into() } else { format!("{detail} · minimizada") };
            }
            out.push(Found { key: format!("janela:{w}"), window: true, name: short(&t), detail, app: class, title: t.trim().to_string(), minimized });
        }
        Ok(out)
    }

    /// Memória compartilhada com o servidor X (MIT-SHM).
    struct Shm {
        seg: u32,
        ptr: *mut u8,
        size: usize,
    }
    // O ponteiro só é usado pelo fio dono do capturador.
    unsafe impl Send for Shm {}

    impl Shm {
        fn new(conn: &RustConnection, size: usize) -> Option<Self> {
            // SAFETY: segmento privado; marcado para remoção logo depois que o
            // servidor se liga, então some sozinho quando os dois soltam.
            unsafe {
                let id = libc::shmget(libc::IPC_PRIVATE, size, libc::IPC_CREAT | 0o600);
                if id < 0 {
                    return None;
                }
                let ptr = libc::shmat(id, std::ptr::null(), 0);
                if ptr as isize == -1 {
                    libc::shmctl(id, libc::IPC_RMID, std::ptr::null_mut());
                    return None;
                }
                let seg = conn.generate_id().ok();
                let ok = seg.is_some_and(|seg| conn.shm_attach(seg, id as u32, false).ok().and_then(|c| c.check().ok()).is_some());
                libc::shmctl(id, libc::IPC_RMID, std::ptr::null_mut());
                if !ok {
                    libc::shmdt(ptr);
                    return None;
                }
                Some(Shm { seg: seg?, ptr: ptr as *mut u8, size })
            }
        }
        fn free(self, conn: &RustConnection) {
            let _ = conn.shm_detach(self.seg);
            // SAFETY: o ponteiro veio de shmat e não é usado depois daqui.
            unsafe {
                libc::shmdt(self.ptr as *const libc::c_void);
            }
        }
    }

    enum Target {
        Screen { x: i16, y: i16, w: u16, h: u16 },
        Window(Window),
    }

    struct X11 {
        conn: RustConnection,
        root: Window,
        target: Target,
        use_shm: bool,
        shm: Option<Shm>,
        buf: Vec<u8>,
        bpp32: Vec<u8>,
    }

    impl Drop for X11 {
        fn drop(&mut self) {
            if let Some(s) = self.shm.take() {
                s.free(&self.conn);
            }
            let _ = self.conn.flush();
        }
    }

    pub fn open(key: &str) -> Result<Box<dyn Grabber>, String> {
        let (conn, root) = connect()?;
        let target = if let Some(n) = key.strip_prefix("tela:") {
            let i: usize = n.parse().map_err(|_| "tela desconhecida")?;
            let mons = conn
                .extension_information(randr::X11_EXTENSION_NAME)
                .ok()
                .flatten()
                .and_then(|_| conn.randr_query_version(1, 5).ok()?.reply().ok())
                .and_then(|_| conn.randr_get_monitors(root, true).ok()?.reply().ok())
                .map(|r| r.monitors)
                .unwrap_or_default();
            match mons.get(i) {
                Some(m) => Target::Screen { x: m.x, y: m.y, w: m.width, h: m.height },
                None => {
                    let s = &conn.setup().roots[0];
                    Target::Screen { x: 0, y: 0, w: s.width_in_pixels, h: s.height_in_pixels }
                }
            }
        } else if let Some(n) = key.strip_prefix("janela:") {
            let w: Window = n.parse().map_err(|_| "janela desconhecida")?;
            // A moldura (filha da raiz) passa a ter a imagem guardada mesmo
            // coberta; com o compositor do sistema ela já tem.
            if conn.extension_information(composite::X11_EXTENSION_NAME).ok().flatten().is_some()
                && conn.composite_query_version(0, 4).ok().and_then(|c| c.reply().ok()).is_some()
            {
                let mut top = w;
                while let Some(t) = conn.query_tree(top).ok().and_then(|c| c.reply().ok()) {
                    if t.parent == root || t.parent == 0 {
                        break;
                    }
                    top = t.parent;
                }
                let _ = conn.composite_redirect_window(top, composite::Redirect::AUTOMATIC);
            }
            Target::Window(w)
        } else {
            return Err("fonte desconhecida".into());
        };
        // Profundidades de cor com 32 bits por ponto (as únicas que tratamos).
        let bpp32 = conn.setup().pixmap_formats.iter().filter(|f| f.bits_per_pixel == 32).map(|f| f.depth).collect();
        let use_shm = conn.extension_information(shm::X11_EXTENSION_NAME).ok().flatten().is_some()
            && conn.shm_query_version().ok().and_then(|c| c.reply().ok()).is_some();
        Ok(Box::new(X11 { conn, root, target, use_shm, shm: None, buf: vec![], bpp32 }))
    }

    fn kind(e: &ReplyError) -> Option<ErrorKind> {
        match e {
            ReplyError::X11Error(x) => Some(x.error_kind),
            _ => None,
        }
    }

    impl Grabber for X11 {
        fn grab(&mut self) -> Result<Image<'_>, GrabError> {
            let (drawable, x, y, w, h) = match self.target {
                Target::Screen { x, y, w, h } => (self.root, x, y, w, h),
                Target::Window(win) => {
                    let g = self.conn.get_geometry(win).map_err(|e| GrabError::Failed(e.to_string()))?.reply();
                    match g {
                        Ok(g) => (win, 0, 0, g.width, g.height),
                        Err(e) if matches!(kind(&e), Some(ErrorKind::Window | ErrorKind::Drawable)) => return Err(GrabError::Gone),
                        Err(e) => return Err(GrabError::Failed(e.to_string())),
                    }
                }
            };
            let size = w as usize * h as usize * 4;
            if size == 0 {
                return Err(GrabError::NotReady("A janela está sem tamanho.".into()));
            }
            let minimized = || GrabError::NotReady("A janela está minimizada ou em outra área de trabalho. Deixe-a aberta (pode ficar atrás de outras).".into());
            if self.use_shm {
                if self.shm.as_ref().is_some_and(|s| s.size < size) {
                    let s = self.shm.take().unwrap();
                    s.free(&self.conn);
                }
                if self.shm.is_none() {
                    self.shm = Shm::new(&self.conn, size);
                    if self.shm.is_none() {
                        self.use_shm = false;
                    }
                }
            }
            let depth;
            if let Some(s) = &self.shm {
                let r = self
                    .conn
                    .shm_get_image(drawable, x, y, w, h, !0, ImageFormat::Z_PIXMAP.into(), s.seg, 0)
                    .map_err(|e| GrabError::Failed(e.to_string()))?
                    .reply();
                match r {
                    Ok(r) => depth = r.depth,
                    Err(e) => {
                        return Err(match kind(&e) {
                            Some(ErrorKind::Match) => minimized(),
                            Some(ErrorKind::Window | ErrorKind::Drawable) => GrabError::Gone,
                            _ => GrabError::Failed(e.to_string()),
                        })
                    }
                }
            } else {
                let r = self
                    .conn
                    .get_image(ImageFormat::Z_PIXMAP, drawable, x, y, w, h, !0)
                    .map_err(|e| GrabError::Failed(e.to_string()))?
                    .reply();
                match r {
                    Ok(r) => {
                        depth = r.depth;
                        self.buf = r.data;
                    }
                    Err(e) => {
                        return Err(match kind(&e) {
                            Some(ErrorKind::Match) => minimized(),
                            Some(ErrorKind::Window | ErrorKind::Drawable) => GrabError::Gone,
                            _ => GrabError::Failed(e.to_string()),
                        })
                    }
                }
            }
            if !self.bpp32.contains(&depth) {
                return Err(GrabError::Failed(format!("cores em {depth} bits não são suportadas")));
            }
            let data: &[u8] = match &self.shm {
                // SAFETY: o servidor terminou de escrever (a resposta chegou) e
                // o segmento tem pelo menos `size` bytes.
                Some(s) => unsafe { std::slice::from_raw_parts(s.ptr, size) },
                None => &self.buf,
            };
            if data.len() < size {
                return Err(GrabError::Failed("imagem incompleta".into()));
            }
            Ok(Image { w: w as u32, h: h as u32, stride: w as usize * 4, data })
        }
    }
}

#[cfg(windows)]
mod sys {
    //! Windows: telas com BitBlt e janelas com PrintWindow (que desenha a
    //! janela mesmo coberta, inclusive Chrome e Edge).
    use super::{short, Found, GrabError, Grabber, Image};
    use windows::core::BOOL;
    use windows::core::PWSTR;
    use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM, RECT};
    use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED};
    use windows::Win32::Graphics::Gdi::{
        BitBlt, CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, EnumDisplayMonitors, GdiFlush, GetDC, GetMonitorInfoW,
        ReleaseDC, SelectObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HBITMAP, HDC, HMONITOR, MONITORINFO,
        MONITORINFOEXW, SRCCOPY,
    };
    use windows::Win32::Storage::Xps::{PrintWindow, PRINT_WINDOW_FLAGS, PW_CLIENTONLY};
    use windows::Win32::System::Threading::{
        GetCurrentProcessId, OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetClientRect, GetWindow, GetWindowLongW, GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId, IsIconic,
        IsWindow, IsWindowVisible, GWL_EXSTYLE, GW_OWNER, WS_EX_TOOLWINDOW,
    };

    pub fn unsupported() -> Option<String> {
        None
    }

    /// Nome do programa da janela (ex.: `chrome`), para achar a janela de novo
    /// quando ele abrir outra vez.
    fn exe_name(pid: u32) -> String {
        // SAFETY: o processo só é consultado e o handle é fechado em seguida.
        unsafe {
            let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return String::new() };
            let mut buf = vec![0u16; 1024];
            let mut len = buf.len() as u32;
            let ok = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len).is_ok();
            let _ = CloseHandle(h);
            if !ok {
                return String::new();
            }
            let path = String::from_utf16_lossy(&buf[..len as usize]);
            std::path::Path::new(&path).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default()
        }
    }

    struct Mon {
        rect: RECT,
        device: String,
        primary: bool,
    }

    fn monitors() -> Vec<Mon> {
        unsafe extern "system" fn cb(m: HMONITOR, _: HDC, _: *mut RECT, data: LPARAM) -> BOOL {
            let list = &mut *(data.0 as *mut Vec<Mon>);
            let mut info = MONITORINFOEXW::default();
            info.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
            if GetMonitorInfoW(m, &mut info as *mut MONITORINFOEXW as *mut MONITORINFO).as_bool() {
                let dev = String::from_utf16_lossy(&info.szDevice);
                list.push(Mon {
                    rect: info.monitorInfo.rcMonitor,
                    device: dev.trim_end_matches('\0').trim_start_matches(r"\\.\").to_string(),
                    primary: info.monitorInfo.dwFlags & 1 != 0,
                });
            }
            true.into()
        }
        let mut list: Vec<Mon> = vec![];
        // SAFETY: o ponteiro para `list` só vale durante a chamada.
        unsafe {
            let _ = EnumDisplayMonitors(None, None, Some(cb), LPARAM(&mut list as *mut Vec<Mon> as isize));
        }
        list
    }

    pub fn list() -> Result<Vec<Found>, String> {
        let mut out = vec![];
        for (i, m) in monitors().iter().enumerate() {
            out.push(Found {
                key: format!("tela:{i}"),
                name: format!("Tela {}", i + 1),
                detail: format!(
                    "{}×{} · {}{}",
                    m.rect.right - m.rect.left,
                    m.rect.bottom - m.rect.top,
                    m.device,
                    if m.primary { " · principal" } else { "" }
                ),
                ..Found::default()
            });
        }
        unsafe extern "system" fn cb(h: HWND, data: LPARAM) -> BOOL {
            let list = &mut *(data.0 as *mut Vec<HWND>);
            list.push(h);
            true.into()
        }
        let mut wins: Vec<HWND> = vec![];
        // SAFETY: o ponteiro para `wins` só vale durante a chamada.
        unsafe {
            let _ = EnumWindows(Some(cb), LPARAM(&mut wins as *mut Vec<HWND> as isize));
        }
        let me = unsafe { GetCurrentProcessId() };
        for h in wins {
            // SAFETY: só leitura de propriedades da janela.
            unsafe {
                if !IsWindowVisible(h).as_bool() || GetWindow(h, GW_OWNER).is_ok_and(|o| !o.is_invalid()) {
                    continue;
                }
                if GetWindowLongW(h, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW.0 != 0 {
                    continue;
                }
                let mut cloaked = 0u32;
                let _ = DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut cloaked as *mut u32 as *mut _, 4);
                if cloaked != 0 {
                    continue;
                }
                let mut pid = 0u32;
                GetWindowThreadProcessId(h, Some(&mut pid));
                if pid == me {
                    continue;
                }
                let n = GetWindowTextLengthW(h);
                if n <= 0 {
                    continue;
                }
                let mut buf = vec![0u16; n as usize + 1];
                let got = GetWindowTextW(h, &mut buf);
                let t = String::from_utf16_lossy(&buf[..got.max(0) as usize]);
                if t.trim().is_empty() || t == "Program Manager" {
                    continue;
                }
                let minimized = IsIconic(h).as_bool();
                let app = exe_name(pid);
                let detail = match (app.is_empty(), minimized) {
                    (_, false) => app.clone(),
                    (true, true) => "minimizada".to_string(),
                    (false, true) => format!("{app} · minimizada"),
                };
                out.push(Found { key: format!("janela:{}", h.0 as isize), window: true, name: short(&t), detail, app, title: t.trim().to_string(), minimized });
            }
        }
        Ok(out)
    }

    enum Target {
        Screen(RECT),
        Window(HWND),
    }

    struct Gdi {
        target: Target,
        dc: HDC,
        bmp: HBITMAP,
        bits: *mut u8,
        w: i32,
        h: i32,
    }
    // Os objetos do GDI só são usados pelo fio dono do capturador.
    unsafe impl Send for Gdi {}

    impl Gdi {
        fn free(&mut self) {
            // SAFETY: objetos criados por `ensure`, soltos uma vez só.
            unsafe {
                if !self.bmp.is_invalid() {
                    let _ = DeleteObject(self.bmp.into());
                }
                if !self.dc.is_invalid() {
                    let _ = DeleteDC(self.dc);
                }
            }
            self.bmp = HBITMAP::default();
            self.dc = HDC::default();
            self.bits = std::ptr::null_mut();
            self.w = 0;
            self.h = 0;
        }

        fn ensure(&mut self, w: i32, h: i32) -> Result<(), GrabError> {
            if w == self.w && h == self.h && !self.bits.is_null() {
                return Ok(());
            }
            self.free();
            // SAFETY: chamadas comuns do GDI; o resultado é conferido.
            unsafe {
                let screen = GetDC(None);
                self.dc = CreateCompatibleDC(Some(screen));
                let bmi = BITMAPINFO {
                    bmiHeader: BITMAPINFOHEADER {
                        biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                        biWidth: w,
                        biHeight: -h, // de cima para baixo
                        biPlanes: 1,
                        biBitCount: 32,
                        biCompression: BI_RGB.0,
                        ..Default::default()
                    },
                    ..Default::default()
                };
                let mut bits = std::ptr::null_mut();
                let bmp = CreateDIBSection(Some(screen), &bmi, DIB_RGB_COLORS, &mut bits, None, 0);
                ReleaseDC(None, screen);
                let bmp = bmp.map_err(|e| GrabError::Failed(e.to_string()))?;
                SelectObject(self.dc, bmp.into());
                self.bmp = bmp;
                self.bits = bits as *mut u8;
            }
            self.w = w;
            self.h = h;
            Ok(())
        }
    }

    impl Drop for Gdi {
        fn drop(&mut self) {
            self.free();
        }
    }

    pub fn open(key: &str) -> Result<Box<dyn Grabber>, String> {
        let target = if let Some(n) = key.strip_prefix("tela:") {
            let i: usize = n.parse().map_err(|_| "tela desconhecida")?;
            let m = monitors().into_iter().nth(i).ok_or("essa tela não existe mais")?;
            Target::Screen(m.rect)
        } else if let Some(n) = key.strip_prefix("janela:") {
            let h: isize = n.parse().map_err(|_| "janela desconhecida")?;
            Target::Window(HWND(h as *mut _))
        } else {
            return Err("fonte desconhecida".into());
        };
        Ok(Box::new(Gdi { target, dc: HDC::default(), bmp: HBITMAP::default(), bits: std::ptr::null_mut(), w: 0, h: 0 }))
    }

    impl Grabber for Gdi {
        fn grab(&mut self) -> Result<Image<'_>, GrabError> {
            match self.target {
                Target::Screen(r) => {
                    let (w, h) = (r.right - r.left, r.bottom - r.top);
                    self.ensure(w, h)?;
                    // SAFETY: copia da tela para o bitmap deste capturador.
                    unsafe {
                        let screen = GetDC(None);
                        let ok = BitBlt(self.dc, 0, 0, w, h, Some(screen), r.left, r.top, SRCCOPY);
                        ReleaseDC(None, screen);
                        ok.map_err(|e| GrabError::Failed(e.to_string()))?;
                        let _ = GdiFlush();
                    }
                }
                Target::Window(hwnd) => {
                    // SAFETY: só leitura da janela e cópia para o bitmap.
                    unsafe {
                        if !IsWindow(Some(hwnd)).as_bool() {
                            return Err(GrabError::Gone);
                        }
                        if IsIconic(hwnd).as_bool() {
                            return Err(GrabError::NotReady("A janela está minimizada. Deixe-a aberta (pode ficar atrás de outras).".into()));
                        }
                        let mut rc = RECT::default();
                        GetClientRect(hwnd, &mut rc).map_err(|e| GrabError::Failed(e.to_string()))?;
                        let (w, h) = (rc.right - rc.left, rc.bottom - rc.top);
                        if w <= 0 || h <= 0 {
                            return Err(GrabError::NotReady("A janela está sem tamanho.".into()));
                        }
                        self.ensure(w, h)?;
                        // PW_RENDERFULLCONTENT (2): pega também o que a placa de vídeo desenha.
                        if !PrintWindow(hwnd, self.dc, PRINT_WINDOW_FLAGS(PW_CLIENTONLY.0 | 2)).as_bool() {
                            return Err(GrabError::Failed("a janela não deixou copiar".into()));
                        }
                        let _ = GdiFlush();
                    }
                }
            }
            let size = self.w as usize * self.h as usize * 4;
            // SAFETY: o bitmap tem `w*h*4` bytes e o GDI terminou de desenhar.
            let data = unsafe { std::slice::from_raw_parts(self.bits, size) };
            Ok(Image { w: self.w as u32, h: self.h as u32, stride: self.w as usize * 4, data })
        }
    }
}

#[cfg(not(any(target_os = "linux", windows)))]
mod sys {
    use super::{Found, Grabber};
    pub fn unsupported() -> Option<String> {
        Some("A captura de tela ainda não existe neste sistema.".into())
    }
    pub fn list() -> Result<Vec<Found>, String> {
        Ok(vec![])
    }
    pub fn open(_: &str) -> Result<Box<dyn Grabber>, String> {
        Err("A captura de tela ainda não existe neste sistema.".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn win(key: &str, app: &str, title: &str, minimized: bool) -> Found {
        Found { key: key.into(), window: true, name: title.into(), app: app.into(), title: title.into(), minimized, ..Found::default() }
    }
    fn saved_win(device: &str, app: &str, title: &str) -> capture::Saved {
        capture::Saved { device: device.into(), name: title.into(), app: app.into(), title: title.into(), ..Default::default() }
    }

    #[test]
    fn slugs_are_safe() {
        assert_eq!(slug("Google-chrome"), "google-chrome");
        assert_eq!(slug("  Visualizador de Documentos!! "), "visualizador-de-documentos");
        assert_eq!(slug("ÉÉ"), "");
        assert_eq!(capture::camera_id(&format!("janela:{}", slug("obs.exe"))), "pc-janela-obs-exe");
    }

    #[test]
    fn window_keeps_its_id_after_the_program_opens_again() {
        let saved = vec![saved_win("janela:google-chrome", "Google-chrome", "Live - YouTube")];
        // Mesmo programa e título: o mesmo id.
        assert_eq!(window_device(&saved, |_| false, "Google-chrome", "Live - YouTube"), "janela:google-chrome");
        // Abriu de novo com outro título e a antiga não está capturando: o mesmo id.
        assert_eq!(window_device(&saved, |_| false, "google-chrome", "Outra"), "janela:google-chrome");
        // A antiga está capturando: outra janela do mesmo programa ganha id novo.
        assert_eq!(window_device(&saved, |d| d == "janela:google-chrome", "Google-chrome", "WhatsApp"), "janela:google-chrome-2");
        // Programa novo.
        assert_eq!(window_device(&saved, |_| false, "Evince", "Avisos.pdf"), "janela:evince");
        assert_eq!(window_device(&saved, |_| false, "", "Sem classe"), "janela:janela");
    }

    #[test]
    fn finds_the_window_again() {
        let found = vec![
            win("janela:1", "Google-chrome", "WhatsApp", true),
            win("janela:2", "Google-chrome", "Live - YouTube", false),
            win("janela:3", "Google-chrome", "Notícias", false),
            win("janela:4", "Evince", "Avisos.pdf", false),
        ];
        let s = saved_win("janela:google-chrome", "Google-chrome", "Live - YouTube");
        assert_eq!(find_window(&found, &s, &[]).unwrap().key, "janela:2", "mesmo título");
        let other = saved_win("janela:google-chrome", "Google-chrome", "Título que mudou");
        assert_eq!(find_window(&found, &other, &[]).unwrap().key, "janela:2", "do mesmo programa, a primeira que não está minimizada");
        assert_eq!(find_window(&found, &other, &["janela:2".into()]).unwrap().key, "janela:3", "a já capturada fica de fora");
        assert!(find_window(&found, &saved_win("janela:vlc", "vlc", "Filme"), &[]).is_none(), "programa fechado: espera");
    }

    /// Janelas de verdade: cada uma é achada de novo pelo programa e título,
    /// como ao abrir o Lumen. `cargo test -p lumen-desktop screencap -- --ignored`.
    #[test]
    #[ignore]
    #[cfg(target_os = "linux")]
    fn finds_real_windows_again() {
        let found = sys::list().expect("lista");
        let wins: Vec<&Found> = found.iter().filter(|f| f.window).collect();
        assert!(!wins.is_empty(), "nenhuma janela aberta");
        let mut saved: Vec<capture::Saved> = vec![];
        for f in &wins {
            // As já adicionadas estão capturando (como ao adicionar uma por uma).
            let device = window_device(&saved, |d| saved.iter().any(|s| s.device == d), &f.app, &f.title);
            eprintln!("{} · programa “{}” · {} → {device}", f.key, f.app, f.title);
            let s = capture::Saved { device, name: f.name.clone(), app: f.app.clone(), title: f.title.clone(), ..Default::default() };
            let again = find_window(&found, &s, &[]).expect("achar de novo");
            assert_eq!(again.title, f.title);
            saved.push(s);
        }
        let mut ids: Vec<&String> = saved.iter().map(|s| &s.device).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), saved.len(), "cada janela com um id");
    }

    /// Captura de verdade (precisa de uma área de trabalho X11):
    /// `cargo test -p lumen-desktop screencap -- --ignored --nocapture`.
    #[test]
    #[ignore]
    #[cfg(target_os = "linux")]
    fn grabs_real_screen() {
        let list = sys::list().expect("lista");
        assert!(list.iter().any(|f| !f.window), "nenhuma tela");
        for f in &list {
            eprintln!("{} · {} · {}", f.key, f.name, f.detail);
        }
        for f in list.iter().take(2) {
            let mut g = sys::open(&f.key).expect("abrir");
            let t = Instant::now();
            let img = g.grab().ok().expect("quadro");
            let (w, h) = (img.w, img.h);
            let grab_ms = t.elapsed().as_millis();
            let t = Instant::now();
            let (rgb, ow, oh) = lumen_frames::to_rgb(&img, 1920, 1080);
            let conv_ms = t.elapsed().as_millis();
            let t = Instant::now();
            let jpg = lumen_frames::encode_jpeg(&rgb, ow, oh);
            eprintln!("{} {w}×{h}: captura {grab_ms} ms, conversão {conv_ms} ms, JPEG {} ms ({} KB)", f.key, t.elapsed().as_millis(), jpg.len() / 1024);
            assert!(jpg.len() > 1000);
        }
    }
}
