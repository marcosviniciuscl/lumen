//! Ponte com a libmpv, carregada na hora (sem precisar dela para compilar).
//!
//! O vídeo é desenhado pela API de renderização "sw" da libmpv: a cada quadro
//! novo ela escreve os pixels (RGB) num buffer nosso, que vira textura no
//! wgpu. A decodificação continua na placa de vídeo quando dá (`hwdec`).
//!
//! O quadro sai no tamanho do arquivo e sem girar: reduzir e girar é com a
//! placa de vídeo. Assim a cor passa pelo caminho rápido do swscale (YUV 4:2:0
//! do mesmo tamanho), que gasta de metade a um quarto do conversor padrão da
//! libmpv (zimg). Girar aqui dentro também não dá: com esta API a libmpv
//! derruba o programa em vídeo de celular em pé (rotação marcada no arquivo).
//!
//! Onde procurar a biblioteca, em ordem:
//! 1. `LUMEN_LIBMPV` (caminho do arquivo);
//! 2. ao lado do executável e em `lib/` (instalador do Windows, AppImage);
//! 3. `vendor/` do projeto (desenvolvimento);
//! 4. o sistema (`libmpv.so.2`, `libmpv-2.dll`...).

use std::ffi::{c_char, c_double, c_int, c_void, CStr, CString};
use std::path::PathBuf;
use std::ptr;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use anyhow::{anyhow, bail, Result};
use libloading::Library;

#[repr(C)]
struct Handle {
    _p: [u8; 0],
}
#[repr(C)]
struct RenderCtx {
    _p: [u8; 0],
}

#[repr(C)]
struct RenderParam {
    kind: c_int,
    data: *mut c_void,
}

#[repr(C)]
struct Event {
    event_id: c_int,
    error: c_int,
    reply_userdata: u64,
    data: *mut c_void,
}

/// Valor de uma propriedade acompanhada (`mpv_event_property`).
#[repr(C)]
struct EventProperty {
    name: *const c_char,
    format: c_int,
    data: *mut c_void,
}

const EVENT_PROPERTY: c_int = 22;
/// Resposta de `mpv_get_property_async`.
const EVENT_GET_REPLY: c_int = 3;
/// Quem perguntou (0 = o mudo do sistema, `system_mute`).
const ASK_POSITION: u64 = 1;
const ASK_PEAK: u64 = 2;

/// O que o desenho precisa saber a cada quadro. A libmpv avisa quando muda (`drain_events`):
/// perguntar (`get_property`) espera a libmpv, que às vezes espera o quadro que ainda não foi
/// desenhado, e o telão parava 0,2 s (ao repetir o vídeo, por exemplo).
///
/// Só entra aqui o que a libmpv avisa de verdade (a lista `mp_event_property_change` do `command.c`
/// dela). O `ao-mute` não está lá: acompanhado por aqui, o mudo do sistema nunca era visto e o vídeo
/// ficava sem som (`system_mute`).
const WATCHED: [(&str, c_int); 6] = [
    ("dwidth", FORMAT_INT64),
    ("dheight", FORMAT_INT64),
    ("current-tracks/video/demux-rotation", FORMAT_INT64),
    ("pause", FORMAT_FLAG),
    ("eof-reached", FORMAT_FLAG),
    ("paused-for-cache", FORMAT_FLAG),
];

/// Mede o som antes do volume (tela de Som): o pico de cada meio décimo de segundo, em dB.
const METER: &str = "@medidor:lavfi=[astats=metadata=1:reset=3:measure_overall=Peak_level:measure_perchannel=none]";
/// Quantos dB abaixo do máximo os picos podem chegar (0 = sem limite). Vale para todos os players.
static LIMIT: AtomicU8 = AtomicU8::new(0);

pub fn set_limit(db: u8) {
    LIMIT.store(db.min(24), Ordering::Relaxed);
}

/// Os filtros de som: o limitador e, depois dele, o medidor.
fn filters(limit: u8) -> String {
    if limit == 0 {
        return METER.into();
    }
    format!("lavfi=[alimiter=limit={:.4}:attack=5:release=80:level=false],{METER}", 10f32.powf(-f32::from(limit) / 20.0))
}

const METER_KEY: &CStr = c"af-metadata/medidor/by-key/lavfi.astats.Overall.Peak_level";

const FORMAT_STRING: c_int = 1;
const FORMAT_FLAG: c_int = 3;
const FORMAT_INT64: c_int = 4;
const FORMAT_DOUBLE: c_int = 5;

const PARAM_INVALID: c_int = 0;
const PARAM_API_TYPE: c_int = 1;
const PARAM_NEXT_FRAME_INFO: c_int = 11;
const PARAM_BLOCK_FOR_TARGET_TIME: c_int = 12;
const PARAM_SW_SIZE: c_int = 17;
const PARAM_SW_FORMAT: c_int = 18;
const PARAM_SW_STRIDE: c_int = 19;
const PARAM_SW_POINTER: c_int = 20;

const UPDATE_FRAME: u64 = 1;
const FRAME_REDRAW: u64 = 2;

/// Quadro com menos que isto para a hora dele já pode ir para a tela (o vsync ainda segura um pouco).
const EARLY: Duration = Duration::from_millis(10);
/// Até este tanto de pontos o quadro vem inteiro (a placa reduz); acima (4K), a libmpv reduz.
const WHOLE: u64 = 2560 * 1600;

#[repr(C)]
struct FrameInfo {
    flags: u64,
    target: i64,
}

/// Quanto falta (µs) para a hora do quadro. A documentação diz microssegundos, no relógio de
/// `mpv_get_time_us`, mas a libmpv 0.40 manda nanossegundos: um número longe demais é isso.
fn time_left(target: i64, now_us: i64) -> i64 {
    let target = if target > now_us + 10_000_000 { target / 1000 } else { target };
    target - now_us
}

type FnCreate = unsafe extern "C" fn() -> *mut Handle;
type FnInitialize = unsafe extern "C" fn(*mut Handle) -> c_int;
type FnSetOptionString = unsafe extern "C" fn(*mut Handle, *const c_char, *const c_char) -> c_int;
type FnSetPropertyString = unsafe extern "C" fn(*mut Handle, *const c_char, *const c_char) -> c_int;
type FnGetProperty = unsafe extern "C" fn(*mut Handle, *const c_char, c_int, *mut c_void) -> c_int;
type FnCommand = unsafe extern "C" fn(*mut Handle, *mut *const c_char) -> c_int;
type FnTerminateDestroy = unsafe extern "C" fn(*mut Handle);
type FnWaitEvent = unsafe extern "C" fn(*mut Handle, c_double) -> *mut Event;
type FnErrorString = unsafe extern "C" fn(c_int) -> *const c_char;
type FnRenderCreate = unsafe extern "C" fn(*mut *mut RenderCtx, *mut Handle, *mut RenderParam) -> c_int;
type FnRenderUpdate = unsafe extern "C" fn(*mut RenderCtx) -> u64;
type FnRenderRender = unsafe extern "C" fn(*mut RenderCtx, *mut RenderParam) -> c_int;
type FnRenderFree = unsafe extern "C" fn(*mut RenderCtx);
type FnRenderInfo = unsafe extern "C" fn(*mut RenderCtx, RenderParam) -> c_int;
type FnObserve = unsafe extern "C" fn(*mut Handle, u64, *const c_char, c_int) -> c_int;
type FnGetAsync = unsafe extern "C" fn(*mut Handle, u64, *const c_char, c_int) -> c_int;
type FnTimeUs = unsafe extern "C" fn(*mut Handle) -> i64;
type FnFree = unsafe extern "C" fn(*mut c_void);

/// As funções da libmpv que o Lumen usa.
pub struct Api {
    _lib: Library,
    pub path: PathBuf,
    create: FnCreate,
    initialize: FnInitialize,
    set_option_string: FnSetOptionString,
    set_property_string: FnSetPropertyString,
    get_property: FnGetProperty,
    command: FnCommand,
    terminate_destroy: FnTerminateDestroy,
    wait_event: FnWaitEvent,
    error_string: FnErrorString,
    render_create: FnRenderCreate,
    render_update: FnRenderUpdate,
    render_render: FnRenderRender,
    render_free: FnRenderFree,
    render_info: FnRenderInfo,
    time_us: FnTimeUs,
    observe: FnObserve,
    get_async: FnGetAsync,
    free: FnFree,
}

fn candidates() -> Vec<PathBuf> {
    let names: &[&str] = if cfg!(windows) {
        &["libmpv-2.dll", "mpv-2.dll", "mpv-1.dll"]
    } else if cfg!(target_os = "macos") {
        &["libmpv.2.dylib", "libmpv.dylib"]
    } else {
        &["libmpv.so.2", "libmpv.so.1", "libmpv.so"]
    };
    let mut out = vec![];
    if let Some(p) = std::env::var_os("LUMEN_LIBMPV") {
        out.push(PathBuf::from(p));
    }
    let mut dirs = vec![];
    if let Some(exe) = std::env::current_exe().ok().and_then(|e| e.parent().map(|p| p.to_path_buf())) {
        dirs.push(exe.join("lib"));
        dirs.push(exe.join("../lib/lumen"));
        dirs.push(exe.join("../lib"));
        dirs.push(exe.clone());
    }
    if let Some(appdir) = std::env::var_os("APPDIR") {
        dirs.push(PathBuf::from(appdir).join("usr/lib"));
    }
    let vendor = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../apps/desktop/src-tauri/vendor");
    dirs.push(vendor.join(if cfg!(windows) { "windows" } else { "linux" }));
    for d in dirs {
        for n in names {
            out.push(d.join(n));
        }
    }
    // Por último, o carregador do sistema procura sozinho.
    out.extend(names.iter().map(PathBuf::from));
    out
}

static API: OnceLock<Option<Arc<Api>>> = OnceLock::new();

/// A libmpv, se encontrada. Procura só uma vez.
pub fn api() -> Option<Arc<Api>> {
    API.get_or_init(|| match Api::load() {
        Ok(a) => {
            tracing::info!("libmpv carregada de {}", a.path.display());
            c_numeric();
            Some(Arc::new(a))
        }
        Err(e) => {
            tracing::warn!("libmpv indisponível: {e}");
            None
        }
    })
    .clone()
}

/// A libmpv só funciona com números no formato "C" (ponto decimal); o GTK
/// põe o do sistema (vírgula no português) e aí `mpv_create` falha. Só a
/// parte numérica muda: datas e textos continuam em português.
fn c_numeric() {
    #[cfg(unix)]
    // SAFETY: chamado uma vez, ao carregar a libmpv.
    unsafe {
        libc::setlocale(libc::LC_NUMERIC, c"C".as_ptr());
    }
}

impl Api {
    fn load() -> Result<Self> {
        let mut last = String::from("nenhum arquivo encontrado");
        for path in candidates() {
            if path.components().count() > 1 && !path.exists() {
                continue;
            }
            // SAFETY: carregar a libmpv roda só os construtores dela.
            match unsafe { Library::new(&path) } {
                Ok(lib) => return Self::from_lib(lib, path),
                Err(e) => last = format!("{}: {e}", path.display()),
            }
        }
        bail!("{last}")
    }

    fn from_lib(lib: Library, path: PathBuf) -> Result<Self> {
        unsafe fn sym<T: Copy>(lib: &Library, name: &[u8]) -> Result<T> {
            // SAFETY: o tipo T é a assinatura C documentada da libmpv.
            unsafe { lib.get::<T>(name).map(|s| *s).map_err(|e| anyhow!("{}: {e}", String::from_utf8_lossy(name))) }
        }
        // SAFETY: os símbolos e as assinaturas seguem client.h e render.h da libmpv 2.x.
        unsafe {
            Ok(Self {
                create: sym(&lib, b"mpv_create\0")?,
                initialize: sym(&lib, b"mpv_initialize\0")?,
                set_option_string: sym(&lib, b"mpv_set_option_string\0")?,
                set_property_string: sym(&lib, b"mpv_set_property_string\0")?,
                get_property: sym(&lib, b"mpv_get_property\0")?,
                command: sym(&lib, b"mpv_command\0")?,
                terminate_destroy: sym(&lib, b"mpv_terminate_destroy\0")?,
                wait_event: sym(&lib, b"mpv_wait_event\0")?,
                error_string: sym(&lib, b"mpv_error_string\0")?,
                render_create: sym(&lib, b"mpv_render_context_create\0")?,
                render_update: sym(&lib, b"mpv_render_context_update\0")?,
                render_render: sym(&lib, b"mpv_render_context_render\0")?,
                render_free: sym(&lib, b"mpv_render_context_free\0")?,
                render_info: sym(&lib, b"mpv_render_context_get_info\0")?,
                time_us: sym(&lib, b"mpv_get_time_us\0")?,
                observe: sym(&lib, b"mpv_observe_property\0")?,
                get_async: sym(&lib, b"mpv_get_property_async\0")?,
                free: sym(&lib, b"mpv_free\0")?,
                _lib: lib,
                path,
            })
        }
    }

    fn err(&self, code: c_int) -> String {
        // SAFETY: mpv_error_string devolve um texto estático.
        unsafe { CStr::from_ptr((self.error_string)(code)).to_string_lossy().into_owned() }
    }
}

/// Como o player deve se comportar.
#[derive(Debug, Clone)]
pub struct PlayerOptions {
    /// Toca o som (só o telão principal).
    pub audio: bool,
    /// Decodificação pela placa de vídeo.
    pub hwdec: bool,
    /// Desenha os quadros. Desligado: só o som (`sound::Track`).
    pub video: bool,
    /// Aparelho de som (`name` de `audio_devices`); `None` = o padrão do sistema.
    pub device: Option<String>,
}

/// Um player da libmpv com a saída "sw" (quadros em RGB na memória).
pub struct Player {
    api: Arc<Api>,
    handle: *mut Handle,
    render: *mut RenderCtx,
    /// Quadro mais recente (RGBX, linhas com `stride` bytes).
    buf: Vec<u8>,
    pub frame_w: u32,
    pub frame_h: u32,
    pub stride: usize,
    /// Últimos valores que a libmpv avisou (`WATCHED`, só com vídeo).
    seen: [Option<i64>; WATCHED.len()],
    /// Última resposta sobre o mudo do sistema e a pergunta que ainda espera (`system_mute`).
    sys_mute: Option<bool>,
    asked: Option<Instant>,
    /// Onde o som está e o pico dele (`ask_sound`).
    heard: Option<(f64, Instant)>,
    peak: Option<f32>,
    /// O limite que está nos filtros (`set_limit`).
    limit: u8,
    asked_sound: Option<Instant>,
    loaded: Option<String>,
    /// Últimos valores enviados (a thread de desenho repete a cada quadro;
    /// cada envio acorda a libmpv).
    props: std::collections::HashMap<String, String>,
}

// SAFETY: a libmpv é thread-safe; cada Player é usado por uma thread por vez.
unsafe impl Send for Player {}

impl Player {
    pub fn new(api: Arc<Api>, opts: &PlayerOptions) -> Result<Self> {
        // SAFETY: chamadas da API C seguindo a ordem documentada:
        // create → opções → initialize → render_context_create.
        unsafe {
            let handle = (api.create)();
            if handle.is_null() {
                bail!("mpv_create falhou (LC_NUMERIC precisa ser \"C\")");
            }
            let mut p = Self { api, handle, render: ptr::null_mut(), buf: vec![], frame_w: 0, frame_h: 0, stride: 0, seen: [None; WATCHED.len()], sys_mute: None, asked: None, heard: None, peak: None, limit: LIMIT.load(Ordering::Relaxed), asked_sound: None, loaded: None, props: Default::default() };
            let hw = if opts.hwdec { "auto-copy-safe" } else { "no" };
            let device = opts.device.clone().unwrap_or_else(|| "auto".into());
            let af = filters(p.limit);
            for (k, v) in [
                ("vo", if opts.video { "libmpv" } else { "null" }),
                ("vid", if opts.video { "auto" } else { "no" }),
                ("audio-device", device.as_str()),
                // Nome que aparece no mixer de som do sistema.
                ("audio-client-name", "Lumen"),
                ("hwdec", hw),
                ("keep-open", "yes"),
                ("idle", "yes"),
                ("osc", "no"),
                ("input-default-bindings", "no"),
                ("input-vo-keyboard", "no"),
                ("terminal", "no"),
                ("msg-level", "all=error"),
                ("audio-display", "no"),
                ("sub-auto", "no"),
                ("image-display-duration", "inf"),
                // Vídeo que está no celular: desiste do que não responde e abre de novo (`Follow`).
                ("network-timeout", "8"),
                ("af", af.as_str()),
                ("audio", if opts.audio { "auto" } else { "no" }),
                // Conversão de cor no processador (API "sw"): o caminho rápido do swscale, que
                // só vale para os planos separados (a placa entrega NV12). Num projetor não muda
                // nada e custa de metade a um quarto do zimg.
                ("sws-allow-zimg", "no"),
                ("sws-fast", "yes"),
                ("sws-scaler", "fast-bilinear"),
                ("vf", "format=yuv420p"),
                // Quem gira é a placa de vídeo (`turn`): a libmpv cai ao girar nesta API.
                ("video-rotate", "no"),
            ] {
                p.option(k, v);
            }
            let rc = (p.api.initialize)(p.handle);
            if rc < 0 {
                bail!("mpv_initialize: {}", p.api.err(rc));
            }
            if !opts.video {
                return Ok(p);
            }
            let sw = CString::new("sw").unwrap();
            let mut params = [
                RenderParam { kind: PARAM_API_TYPE, data: sw.as_ptr() as *mut c_void },
                RenderParam { kind: PARAM_INVALID, data: ptr::null_mut() },
            ];
            let rc = (p.api.render_create)(&mut p.render, p.handle, params.as_mut_ptr());
            if rc < 0 {
                bail!("mpv_render_context_create: {}", p.api.err(rc));
            }
            for (i, (name, format)) in WATCHED.iter().enumerate() {
                let name = CString::new(*name).unwrap();
                (p.api.observe)(p.handle, i as u64 + 1, name.as_ptr(), *format);
            }
            Ok(p)
        }
    }

    fn option(&mut self, k: &str, v: &str) {
        let (k, v) = (CString::new(k).unwrap(), CString::new(v).unwrap());
        // SAFETY: strings C válidas durante a chamada.
        unsafe { (self.api.set_option_string)(self.handle, k.as_ptr(), v.as_ptr()) };
    }

    pub fn set(&mut self, k: &str, v: &str) {
        if self.props.get(k).is_some_and(|old| old == v) {
            return;
        }
        self.props.insert(k.to_string(), v.to_string());
        self.put(k, v);
    }

    /// Manda sempre, mesmo que já tenha mandado o mesmo valor (`set` pula o repetido).
    fn put(&mut self, k: &str, v: &str) {
        let (k, v) = (CString::new(k).unwrap(), CString::new(v).unwrap());
        // SAFETY: strings C válidas durante a chamada.
        unsafe { (self.api.set_property_string)(self.handle, k.as_ptr(), v.as_ptr()) };
    }

    pub fn command(&mut self, args: &[&str]) -> Result<()> {
        let owned: Vec<CString> = args.iter().map(|a| CString::new(*a).unwrap()).collect();
        let mut ptrs: Vec<*const c_char> = owned.iter().map(|c| c.as_ptr()).collect();
        ptrs.push(ptr::null());
        // SAFETY: lista terminada em NULL, válida durante a chamada.
        let rc = unsafe { (self.api.command)(self.handle, ptrs.as_mut_ptr()) };
        if rc < 0 {
            bail!("mpv {}: {}", args.first().unwrap_or(&""), self.api.err(rc));
        }
        Ok(())
    }

    fn get_f64(&self, k: &str) -> Option<f64> {
        let k = CString::new(k).unwrap();
        let mut v: c_double = 0.0;
        // SAFETY: FORMAT_DOUBLE escreve um double no ponteiro.
        let rc = unsafe { (self.api.get_property)(self.handle, k.as_ptr(), FORMAT_DOUBLE, &mut v as *mut _ as *mut c_void) };
        (rc >= 0).then_some(v)
    }

    /// Propriedade como texto (ex.: `hwdec-current`).
    pub fn get_string(&self, k: &str) -> Option<String> {
        let k = CString::new(k).unwrap();
        let mut v: *mut c_char = ptr::null_mut();
        // SAFETY: FORMAT_STRING escreve um char* alocado pela libmpv, que
        // devolvemos com mpv_free.
        unsafe {
            let rc = (self.api.get_property)(self.handle, k.as_ptr(), FORMAT_STRING, &mut v as *mut _ as *mut c_void);
            if rc < 0 || v.is_null() {
                return None;
            }
            let out = std::ffi::CStr::from_ptr(v).to_string_lossy().into_owned();
            (self.api.free)(v as *mut c_void);
            Some(out)
        }
    }

    pub fn get_flag(&self, k: &str) -> Option<bool> {
        let k = CString::new(k).unwrap();
        let mut v: c_int = 0;
        // SAFETY: FORMAT_FLAG escreve um int no ponteiro.
        let rc = unsafe { (self.api.get_property)(self.handle, k.as_ptr(), FORMAT_FLAG, &mut v as *mut _ as *mut c_void) };
        (rc >= 0).then_some(v != 0)
    }

    /// Abre um arquivo (se já não for o aberto).
    pub fn load(&mut self, path: &str, looped: bool) -> Result<()> {
        self.load_at(path, looped, 0)
    }

    /// Abre já em `start_ms`. A libmpv recusa `seek` enquanto o arquivo carrega: o `seek` logo
    /// depois do `loadfile` se perdia, e a música (depois de uma queda, ou em "Continuar projeção")
    /// tocava do começo até a conferência seguinte.
    pub fn load_at(&mut self, path: &str, looped: bool, start_ms: u64) -> Result<()> {
        if self.loaded.as_deref() == Some(path) {
            return Ok(());
        }
        let start = if start_ms == 0 { "none".to_string() } else { format!("{:.3}", start_ms as f64 / 1000.0) };
        tracing::debug!(target: "lumen::video", "abrindo {} (repetir: {looped}, a partir de {start} s)", if path.starts_with("http://") { "vídeo do celular" } else { path });
        self.set("loop-file", if looped { "inf" } else { "no" });
        self.set("start", &start);
        self.command(&["loadfile", path, "replace"]).inspect_err(|e| tracing::debug!(target: "lumen::video", "loadfile falhou: {e}"))?;
        self.loaded = Some(path.to_string());
        self.frame_w = 0;
        self.frame_h = 0;
        Ok(())
    }

    /// Abre de novo o mesmo arquivo (a rede caiu no meio).
    pub fn reload(&mut self, looped: bool, start_ms: u64) {
        if let Some(path) = self.loaded.take() {
            if self.load_at(&path, looped, start_ms).is_err() {
                self.loaded = Some(path);
            }
        }
    }

    pub fn loaded(&self) -> Option<&str> {
        self.loaded.as_deref()
    }

    pub fn stop(&mut self) {
        if let Some(f) = self.loaded.take() {
            tracing::debug!(target: "lumen::video", "parando {}", if f.starts_with("http://") { "o vídeo do celular" } else { &f });
            let _ = self.command(&["stop"]);
        }
    }

    /// Posição atual (ms).
    pub fn position_ms(&self) -> Option<u64> {
        self.get_f64("time-pos").map(|s| (s.max(0.0) * 1000.0) as u64)
    }

    pub fn seek_ms(&mut self, ms: u64) {
        let s = format!("{:.3}", ms as f64 / 1000.0);
        tracing::debug!(target: "lumen::video", "pulando para {s} s");
        let _ = self.command(&["seek", &s, "absolute"]);
    }

    /// Troca o aparelho de som na hora (`None` = o padrão do sistema).
    pub fn set_device(&mut self, device: Option<&str>) {
        tracing::debug!(target: "lumen::video", "aparelho de som: {}", device.unwrap_or("padrão do sistema"));
        self.set("audio-device", device.unwrap_or("auto"));
    }

    /// Aparelhos de som que a libmpv encontra (sem o "auto", que é o padrão).
    pub fn audio_devices(&self) -> Vec<crate::sound::AudioDevice> {
        let list = self.get_string("audio-device-list").unwrap_or_default();
        let mut v: Vec<crate::sound::AudioDevice> = serde_json::from_str(&list).unwrap_or_default();
        // A saída do navegador é do próprio Lumen (`route.rs`).
        v.retain(|d| d.name != "auto" && !d.name.contains(crate::sound::BROWSER_SINK) && !d.name.contains(crate::computer::SINK));
        v
    }

    pub fn set_paused(&mut self, paused: bool) {
        tracing::debug!(target: "lumen::video", "{}", if paused { "pausa" } else { "toca" });
        self.set("pause", if paused { "yes" } else { "no" });
    }

    pub fn set_volume(&mut self, volume: u8, muted: bool) {
        self.set("volume", &volume.min(100).to_string());
        self.set("mute", if muted { "yes" } else { "no" });
    }

    /// Tamanho do vídeo na tela (já com a proporção certa), quando conhecido.
    pub fn video_size(&self) -> Option<(u32, u32)> {
        let w = self.watched("dwidth")?;
        let h = self.watched("dheight")?;
        (w > 0 && h > 0).then_some((w as u32, h as u32))
    }

    /// Descarta os eventos (a fila da libmpv enche se ninguém ler).
    pub fn drain_events(&mut self) {
        let limit = LIMIT.load(Ordering::Relaxed);
        if limit != self.limit {
            self.limit = limit;
            self.put("af", &filters(limit));
        }
        // SAFETY: wait_event com tempo 0 não bloqueia; o evento pertence à libmpv.
        unsafe {
            loop {
                let e = (self.api.wait_event)(self.handle, 0.0);
                if e.is_null() || (*e).event_id == 0 {
                    break;
                }
                // Os que importam para achar problema (ids da client.h da libmpv).
                match (*e).event_id {
                    EVENT_PROPERTY => self.watch_event(&*e),
                    EVENT_GET_REPLY if (*e).reply_userdata == ASK_POSITION => {
                        // SAFETY: nesta resposta `data` aponta para um mpv_event_property (número).
                        self.heard = match ((*e).data as *const EventProperty).as_ref() {
                            Some(p) if (*e).error >= 0 && p.format == FORMAT_DOUBLE && !p.data.is_null() => {
                                self.asked_sound.map(|t| (*(p.data as *const c_double), t))
                            }
                            _ => None,
                        };
                    }
                    EVENT_GET_REPLY if (*e).reply_userdata == ASK_PEAK => {
                        self.asked_sound = None;
                        // SAFETY: nesta resposta `data` aponta para um mpv_event_property (texto: char**).
                        self.peak = match ((*e).data as *const EventProperty).as_ref() {
                            Some(p) if (*e).error >= 0 && p.format == FORMAT_STRING && !p.data.is_null() => {
                                let text = *(p.data as *const *const c_char);
                                (!text.is_null()).then(|| CStr::from_ptr(text).to_string_lossy().trim().parse().ok()).flatten()
                            }
                            _ => None,
                        };
                    }
                    EVENT_GET_REPLY => {
                        self.asked = None;
                        // SAFETY: nesta resposta `data` aponta para um mpv_event_property (sim/não).
                        self.sys_mute = match ((*e).data as *const EventProperty).as_ref() {
                            Some(p) if (*e).error >= 0 && p.format == FORMAT_FLAG && !p.data.is_null() => Some(*(p.data as *const c_int) != 0),
                            _ => None,
                        };
                    }
                    6 => tracing::debug!(target: "lumen::video", "libmpv: começou o arquivo"),
                    7 => tracing::debug!(target: "lumen::video", "libmpv: terminou o arquivo"),
                    8 => tracing::debug!(target: "lumen::video", "libmpv: arquivo carregado"),
                    17 => tracing::debug!(target: "lumen::video", "libmpv: vídeo reconfigurado"),
                    id => tracing::trace!(target: "lumen::video", "libmpv: evento {id}"),
                }
            }
        }
    }

    /// Desenha o quadro novo, se houver, num tamanho que caiba em `max`
    /// (largura × altura). Devolve `true` quando o buffer mudou.
    pub fn render(&mut self, max: (u32, u32)) -> bool {
        self.drain_events();
        if self.pending().is_none_or(|wait| wait > EARLY) {
            return false;
        }
        let Some((vw, vh)) = self.video_size() else { return false };
        let turn = self.turn();
        // Inteiro: a cor vai pelo caminho rápido e a placa reduz. Só o 4K sai reduzido daqui.
        let k = if vw as u64 * vh as u64 <= WHOLE {
            1.0
        } else {
            let max = if turn % 2 == 1 { (max.1, max.0) } else { max };
            (max.0 as f64 / vw as f64).max(max.1 as f64 / vh as f64).min(1.0)
        };
        let w = ((vw as f64 * k).round() as u32).max(2) & !1;
        let h = ((vh as f64 * k).round() as u32).max(2) & !1;
        let stride = (w as usize * 4).div_ceil(256) * 256;
        if self.buf.len() != stride * h as usize {
            self.buf = vec![0; stride * h as usize];
        }
        let mut size = [w as c_int, h as c_int];
        let fmt = CString::new("rgb0").unwrap();
        let mut stride_v: usize = stride;
        // Sem esperar a hora do quadro: quem espera é o laço do telão (`pending`), senão a câmera
        // e as animações andam no passo do vídeo.
        let mut block: c_int = 0;
        let mut params = [
            RenderParam { kind: PARAM_SW_SIZE, data: size.as_mut_ptr() as *mut c_void },
            RenderParam { kind: PARAM_SW_FORMAT, data: fmt.as_ptr() as *mut c_void },
            RenderParam { kind: PARAM_SW_STRIDE, data: &mut stride_v as *mut usize as *mut c_void },
            RenderParam { kind: PARAM_SW_POINTER, data: self.buf.as_mut_ptr() as *mut c_void },
            RenderParam { kind: PARAM_BLOCK_FOR_TARGET_TIME, data: &mut block as *mut c_int as *mut c_void },
            RenderParam { kind: PARAM_INVALID, data: ptr::null_mut() },
        ];
        // SAFETY: o buffer tem stride × h bytes e vive durante a chamada.
        let rc = unsafe { (self.api.render_render)(self.render, params.as_mut_ptr()) };
        if rc < 0 {
            return false;
        }
        self.frame_w = w;
        self.frame_h = h;
        self.stride = stride;
        true
    }

    pub fn frame(&self) -> &[u8] {
        &self.buf
    }

    /// Há quadro novo esperando? Quanto falta para a hora de mostrá-lo.
    pub fn pending(&mut self) -> Option<Duration> {
        if self.render.is_null() {
            return None;
        }
        let mut info = FrameInfo { flags: 0, target: 0 };
        // SAFETY: render context válido enquanto o Player existir; `info` vive durante a chamada.
        unsafe {
            if (self.api.render_update)(self.render) & UPDATE_FRAME == 0 {
                return None;
            }
            let p = RenderParam { kind: PARAM_NEXT_FRAME_INFO, data: &mut info as *mut FrameInfo as *mut c_void };
            if (self.api.render_info)(self.render, p) < 0 || info.flags & FRAME_REDRAW != 0 || info.target <= 0 {
                return Some(Duration::ZERO);
            }
            let left = time_left(info.target, (self.api.time_us)(self.handle));
            // A libmpv não segura um quadro por muito tempo: além disso é relógio estranho.
            Some(Duration::from_micros(left.clamp(0, 100_000) as u64))
        }
    }

    /// Quanto falta para o quadro que espera poder ir para a tela (`ZERO` = já pode).
    pub fn ready_in(&mut self) -> Option<Duration> {
        self.pending().map(|w| w.saturating_sub(EARLY))
    }

    /// Quartos de volta (sentido horário) que o arquivo pede para o vídeo ficar em pé.
    pub fn turn(&self) -> u8 {
        self.watched("current-tracks/video/demux-rotation").map_or(0, |d| (d.rem_euclid(360) / 90) as u8)
    }

    /// Último valor avisado de uma propriedade de `WATCHED`.
    fn watched(&self, k: &str) -> Option<i64> {
        self.seen[WATCHED.iter().position(|(n, _)| *n == k)?]
    }

    /// Guarda o valor que a libmpv avisou (sem valor = não existe agora).
    ///
    /// # Safety
    /// `e` é um evento `EVENT_PROPERTY` que a libmpv acabou de entregar.
    unsafe fn watch_event(&mut self, e: &Event) {
        let Some(i) = (e.reply_userdata as usize).checked_sub(1).filter(|i| *i < WATCHED.len()) else { return };
        // SAFETY: neste evento `data` aponta para um mpv_event_property; `data` dele é do formato pedido.
        self.seen[i] = unsafe {
            match (e.data as *const EventProperty).as_ref() {
                Some(p) if p.data.is_null() => None,
                Some(p) if p.format == FORMAT_INT64 => Some(*(p.data as *const i64)),
                Some(p) if p.format == FORMAT_FLAG => Some(*(p.data as *const c_int) as i64),
                _ => None,
            }
        };
    }

    /// O sistema de som pôs este player no mudo (não é o mudo do Lumen)? A libmpv não avisa quando
    /// isso muda, então é preciso perguntar de tempos em tempos. Com vídeo, a pergunta não espera
    /// (o telão pararia): a resposta vem na próxima chamada. `None`: ainda não se sabe.
    pub fn system_mute(&mut self) -> Option<bool> {
        if self.render.is_null() {
            return self.get_flag("ao-mute");
        }
        let seen = self.sys_mute.take();
        // No mudo: quem chamou vai tirar; perguntar antes disso traria a resposta velha.
        if seen != Some(true) && self.asked.is_none_or(|t| t.elapsed() > Duration::from_secs(2)) {
            self.asked = Some(Instant::now());
            // SAFETY: nome válido durante a chamada (a libmpv o copia).
            unsafe { (self.api.get_async)(self.handle, 0, c"ao-mute".as_ptr(), FORMAT_FLAG) };
        }
        seen
    }

    /// Pergunta onde o som está e o pico dele, sem esperar (o telão pararia). As respostas chegam
    /// no `drain_events`: `sound_at` e `peak_db`.
    pub fn ask_sound(&mut self) {
        if self.asked_sound.is_some_and(|t| t.elapsed() < Duration::from_secs(2)) {
            return;
        }
        self.asked_sound = Some(Instant::now());
        // SAFETY: nomes válidos durante a chamada (a libmpv os copia).
        unsafe {
            (self.api.get_async)(self.handle, ASK_POSITION, c"audio-pts".as_ptr(), FORMAT_DOUBLE);
            (self.api.get_async)(self.handle, ASK_PEAK, METER_KEY.as_ptr(), FORMAT_STRING);
        }
    }

    /// Ponto do arquivo (s) que se ouvia naquele instante.
    pub fn sound_at(&self) -> Option<(f64, Instant)> {
        self.heard
    }

    /// Pico do som do arquivo, em dB (antes do volume).
    pub fn peak_db(&self) -> Option<f32> {
        self.peak
    }

    /// Tira o mudo que o sistema de som pôs. Vale quantas vezes ele voltar.
    pub fn clear_system_mute(&mut self) {
        self.put("ao-mute", "no");
    }

    /// Uma chave sim/não, sem esperar a libmpv quando ela já avisa (vídeo).
    pub fn flag(&self, k: &str) -> Option<bool> {
        if self.render.is_null() {
            return self.get_flag(k);
        }
        self.watched(k).map(|v| v != 0)
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        // SAFETY: a ordem certa é liberar o render context antes do player.
        unsafe {
            if !self.render.is_null() {
                (self.api.render_free)(self.render);
            }
            (self.api.terminate_destroy)(self.handle);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_time_in_micro_or_nanoseconds() {
        // 60 s de programa aberto, quadro daqui a 25 ms.
        assert_eq!(time_left(60_025_000, 60_000_000), 25_000);
        assert_eq!(time_left(60_025_000_000, 60_000_000), 25_000);
        // Atrasado.
        assert_eq!(time_left(59_990_000, 60_000_000), -10_000);
        assert_eq!(time_left(59_990_000_000, 60_000_000), -10_000);
    }
}
