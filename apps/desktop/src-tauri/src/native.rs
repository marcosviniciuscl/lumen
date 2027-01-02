//! Telões HDMI com o renderizador nativo (wgpu + libmpv, prancha 12).
//!
//! As janelas ficam numa thread própria do winit (o Tauri usa a principal);
//! cada telão desenha na sua thread, no ritmo da tela (vsync). O estado ao
//! vivo chega pelo mesmo canal das outras janelas.
//!
//! Usado em todo telão de apresentação, com ou sem cenas (pedido do usuário: o
//! telão nunca usa a versão web, nem como reserva). Retorno do pregador, retorno
//! técnico e telas pela rede continuam na versão web, menos o celular no modo tela, que recebe
//! vídeo (`phone_screen.rs`).
//!
//! Placa de vídeo: a API escolhida em Desempenho (padrão: Vulkan, DirectX 12 ou
//! Metal); não abrindo, tenta também o OpenGL e, por fim, o desenho feito pelo
//! processador (lavapipe, llvmpipe, WARP), mais lento, e avisa no sino.
//!
//! Cada telão manda uma cópia pequena do que desenha (`Mirror`) para a prévia da
//! janela do operador, pelo servidor local (`/screen/watch`): a janela não precisa
//! decodificar o vídeo e as câmeras de novo, como no OBS.

use std::collections::HashMap;
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use lumen_core::perf::{PerfSettings, Resolution};
use lumen_core::stage::{OutputConfig, OutputRole};
use lumen_core::{GeneralSettings, LiveState};
use lumen_render::{wgpu, Gpu, Output, Settings, Wake};
use tauri::{AppHandle, Emitter, Manager};
use winit::application::ApplicationHandler;
use winit::event::{ElementState, MouseButton, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoop, EventLoopProxy};
use winit::keyboard::{Key, NamedKey};
use winit::window::{Fullscreen, Window, WindowId};

use crate::AppState;

/// Monitor escolhido (como o Tauri vê: nome e posição).
#[derive(Debug, Clone)]
pub struct Target {
    pub name: Option<String>,
    pub position: (i32, i32),
}

/// Onde a janela de um telão está de verdade.
#[derive(Debug, Clone)]
pub struct Place {
    pub monitor: Target,
    pub size: (u32, u32),
    /// Em tela cheia (senão, numa janela comum).
    pub full: bool,
}

#[allow(clippy::large_enum_variant)] // poucas mensagens; não vale a caixa
enum Msg {
    Open { id: String, title: String, target: Option<Target>, settings: Settings, reply: mpsc::Sender<Result<bool, String>> },
    Close(String),
    /// Em que monitor cada telão está (`Native::places`).
    Where(mpsc::Sender<HashMap<String, Place>>),
    State(LiveState),
    Settings(String, Settings),
}

/// Mensagens para a thread de desenho de um telão.
#[allow(clippy::large_enum_variant)]
enum Draw {
    State(LiveState),
    Settings(Settings),
    Resize(u32, u32),
    Mouse,
    Stop,
}

struct Screen {
    id: String,
    window: Arc<Window>,
    tx: mpsc::Sender<Draw>,
    thread: Option<std::thread::JoinHandle<()>>,
    last_click: Option<Instant>,
}

/// Os telões nativos abertos (compartilhado com os comandos do Tauri).
#[derive(Default)]
pub struct Native {
    proxy: Mutex<Option<EventLoopProxy<Msg>>>,
    open: Arc<Mutex<Vec<String>>>,
    /// A placa de vídeo não abriu (nem pelo processador): não tenta de novo.
    broken: Mutex<Option<String>>,
    /// Cópias dos telões abertos (JPEG), para a prévia da janela.
    mirrors: Mutex<HashMap<String, Frames>>,
}

type Frames = lumen_server::watch::Receiver<lumen_server::Bytes>;

/// Põe (ou tira) a cópia de um telão no servidor local.
fn set_mirror(app: &AppHandle, id: &str, frames: Option<Frames>) {
    if let Ok(mut m) = app.state::<Native>().mirrors.lock() {
        match &frames {
            Some(f) => m.insert(id.to_string(), f.clone()),
            None => m.remove(id),
        };
    }
    if let Ok(srv) = app.state::<AppState>().server.lock() {
        if let Some(s) = srv.as_ref() {
            s.set_mirror(id, frames);
        }
    }
}

/// Servidor novo (abriu ou trocou de porta): recebe as cópias dos telões abertos.
pub fn register_mirrors(app: &AppHandle) {
    let list: Vec<(String, Frames)> =
        app.state::<Native>().mirrors.lock().map(|m| m.iter().map(|(k, v)| (k.clone(), v.clone())).collect()).unwrap_or_default();
    if let Ok(srv) = app.state::<AppState>().server.lock() {
        if let Some(s) = srv.as_ref() {
            for (id, f) in list {
                s.set_mirror(&id, Some(f));
            }
        }
    }
}

/// Comprime as cópias do telão fora da linha de desenho. Termina quando o telão fecha.
fn mirror_encoder(id: &str) -> (mpsc::Sender<Vec<u8>>, Frames) {
    use lumen_render::mirror::{MIRROR_H, MIRROR_W};
    let (tx, rx) = mpsc::channel::<Vec<u8>>();
    let (out, frames) = lumen_server::watch::channel(lumen_server::Bytes::new());
    let _ = std::thread::Builder::new().name(format!("lumen-espelho-{id}")).spawn(move || {
        while let Ok(mut rgba) = rx.recv() {
            // Atrasou: só a mais nova interessa.
            while let Ok(newer) = rx.try_recv() {
                rgba = newer;
            }
            let jpg = lumen_frames::encode_jpeg(&lumen_frames::rgba_to_rgb(&rgba), MIRROR_W, MIRROR_H);
            if !jpg.is_empty() {
                out.send_replace(jpg.into());
            }
        }
    });
    (tx, frames)
}

impl Native {
    pub fn is_open(&self, id: &str) -> bool {
        self.open.lock().map(|o| o.iter().any(|x| x == id)).unwrap_or(false)
    }

    pub fn ids(&self) -> Vec<String> {
        self.open.lock().map(|o| o.clone()).unwrap_or_default()
    }

    fn send(&self, m: Msg) -> bool {
        self.proxy.lock().ok().and_then(|p| p.as_ref().map(|p| p.send_event(m).is_ok())).unwrap_or(false)
    }

    pub fn close(&self, id: &str) {
        self.send(Msg::Close(id.to_string()));
    }

    /// Em que monitor a janela de cada telão aberto está de verdade (o vigia de monitores
    /// confere). `None`: a linha das janelas está ocupada, fica para a próxima conferência.
    pub fn places(&self) -> Option<HashMap<String, Place>> {
        if self.ids().is_empty() {
            return Some(HashMap::new());
        }
        let (tx, rx) = mpsc::channel();
        if !self.send(Msg::Where(tx)) {
            return None;
        }
        rx.recv_timeout(Duration::from_millis(800)).ok()
    }
}

/// Esta saída usa o renderizador nativo? Todo telão de apresentação num monitor.
pub fn wants_native(cfg: &OutputConfig) -> bool {
    cfg.role == OutputRole::Presentation && !cfg.network
}

pub(crate) fn settings_for(app: &AppHandle, cfg: &OutputConfig) -> Settings {
    let st = app.state::<AppState>();
    let db = st.engine.db();
    let perf = PerfSettings::load(&db).ok().flatten().unwrap_or_default();
    let general = crate::sound::direct(GeneralSettings::load(&db).unwrap_or_default());
    drop(db);
    // O link público, se ligado (tunnel.rs); senão o endereço na rede.
    let quiz_url = crate::tunnel::quiz_url(app);
    let sound_volume = general.church_volume(lumen_core::mixer::Channel::Video);
    Settings {
        cfg: cfg.clone(),
        transitions: perf.transitions,
        text_effects: perf.text_effects,
        video_backgrounds: perf.video_backgrounds,
        hw_decode: perf.hw_decode,
        max_height: match perf.output_resolution {
            Resolution::P720 => Some(720),
            Resolution::P1080 => Some(1080),
            Resolution::Native => None,
        },
        church: general.church_name,
        media_dir: crate::media::media_dir(app).unwrap_or_default(),
        // Só o telão principal toca o som (senão sairia dobrado).
        audible: cfg.id == "main",
        sound_volume,
        audio_device: general.audio_device,
        sound_fade_ms: general.sound_fade_ms,
        quiz_url,
        quiz_preparing: crate::tunnel::preparing(app),
        dpi: 1.0,
        fps: perf.output_fps,
        end_hold: general.video_end_hold,
        mirror_fps: if perf.live_thumbnails { perf.camera_preview_fps } else { 0 },
        text: general.text,
    }
}

/// API gráfica escolhida em Desempenho e rede (vale ao abrir o primeiro telão).
pub(crate) fn backends(app: &AppHandle) -> Option<lumen_render::wgpu::Backends> {
    use lumen_core::perf::RenderBackend;
    use lumen_render::wgpu::Backends;
    let perf = PerfSettings::load(&app.state::<AppState>().engine.db()).ok().flatten().unwrap_or_default();
    match perf.render_backend {
        RenderBackend::Auto => None,
        RenderBackend::Vulkan => Some(Backends::VULKAN),
        RenderBackend::Gl => Some(Backends::GL),
        RenderBackend::Dx12 => Some(Backends::DX12),
    }
}

/// Abre (ou move) o telão nativo. `Err` = o telão não abriu.
pub fn open(app: &AppHandle, cfg: &OutputConfig, title: &str, target: Option<Target>) -> Result<bool, String> {
    let native = app.state::<Native>();
    if let Some(why) = native.broken.lock().ok().and_then(|b| b.clone()) {
        return Err(why);
    }
    if lumen_render::mpv::api().is_none() {
        // Abre assim mesmo: o vídeo aparece parado (a miniatura).
        crate::notices::add(
            app,
            crate::notices::Level::Warn,
            "screen",
            "Vídeos parados no telão",
            "A libmpv não veio junto: os vídeos aparecem parados, só a imagem.",
            false,
        );
    }
    ensure_thread(app);
    let (reply, rx) = mpsc::channel();
    let ok = native.send(Msg::Open {
        id: cfg.id.clone(),
        title: title.to_string(),
        target,
        settings: settings_for(app, cfg),
        reply,
    });
    if !ok {
        return Err("thread das janelas parou".into());
    }
    match rx.recv_timeout(Duration::from_secs(15)) {
        Ok(Ok(full)) => {
            let _ = app.emit("screens", ());
            Ok(full)
        }
        Ok(Err(e)) => {
            *native.broken.lock().unwrap() = Some(e.clone());
            Err(e)
        }
        Err(_) => Err("o telão nativo não respondeu".into()),
    }
}

/// Configurações mudaram: atualiza os telões abertos (ou devolve para a
/// versão web os que viraram retorno).
pub fn refresh(app: &AppHandle) {
    crate::phone_screen::refresh(app);
    let native = app.state::<Native>();
    let ids = native.ids();
    let st = app.state::<AppState>();
    let outputs = crate::screens::outputs(&st);
    // Abertos na versão web (eram retorno) que agora são telão.
    let broken = native.broken.lock().map(|b| b.is_some()).unwrap_or(true);
    for cfg in outputs.iter().filter(|c| !broken && wants_native(c) && !ids.contains(&c.id)) {
        if app.get_webview_window(&crate::screens::label_for(&cfg.id)).is_some() {
            let (app, id) = (app.clone(), cfg.id.clone());
            std::thread::spawn(move || {
                let _ = crate::screens::open_screen(app, id);
            });
        }
    }
    for id in ids {
        match outputs.iter().find(|o| o.id == id) {
            Some(cfg) if wants_native(cfg) => {
                native.send(Msg::Settings(id.clone(), settings_for(app, cfg)));
            }
            Some(_) => {
                // Virou retorno: reabre na versão web.
                native.close(&id);
                let (app, id) = (app.clone(), id.clone());
                std::thread::spawn(move || {
                    std::thread::sleep(Duration::from_millis(300));
                    let _ = crate::screens::open_screen(app, id);
                });
            }
            None => native.close(&id),
        }
    }
}

fn ensure_thread(app: &AppHandle) {
    let native = app.state::<Native>();
    let mut proxy = native.proxy.lock().unwrap();
    if proxy.is_some() {
        return;
    }
    let (tx, rx) = mpsc::channel();
    let app2 = app.clone();
    let open = native.open.clone();
    std::thread::Builder::new()
        .name("lumen-telões".into())
        .spawn(move || {
            let mut builder = EventLoop::<Msg>::with_user_event();
            #[cfg(target_os = "linux")]
            {
                use winit::platform::x11::EventLoopBuilderExtX11;
                EventLoopBuilderExtX11::with_any_thread(&mut builder, true);
            }
            #[cfg(target_os = "linux")]
            {
                use winit::platform::wayland::EventLoopBuilderExtWayland;
                EventLoopBuilderExtWayland::with_any_thread(&mut builder, true);
            }
            #[cfg(windows)]
            {
                use winit::platform::windows::EventLoopBuilderExtWindows;
                builder.with_any_thread(true);
            }
            let event_loop = match builder.build() {
                Ok(l) => l,
                Err(e) => {
                    tracing::warn!("janelas nativas indisponíveis: {e}");
                    let _ = tx.send(None);
                    return;
                }
            };
            let _ = tx.send(Some(event_loop.create_proxy()));
            let mut handler = Handler { app: app2, open, screens: HashMap::new(), gpu: None };
            if let Err(e) = event_loop.run_app(&mut handler) {
                tracing::warn!("janelas nativas: {e}");
            }
        })
        .expect("thread dos telões");
    *proxy = rx.recv().ok().flatten();
}

struct Handler {
    app: AppHandle,
    open: Arc<Mutex<Vec<String>>>,
    screens: HashMap<WindowId, Screen>,
    gpu: Option<Arc<Gpu>>,
}

impl Handler {
    fn sync_open(&self) {
        if let Ok(mut o) = self.open.lock() {
            *o = self.screens.values().map(|s| s.id.clone()).collect();
        }
    }

    fn close(&mut self, wid: WindowId) {
        if let Some(mut s) = self.screens.remove(&wid) {
            let _ = s.tx.send(Draw::Stop);
            if let Some(t) = s.thread.take() {
                let _ = t.join();
            }
            set_mirror(&self.app, &s.id, None);
            drop(s);
            self.sync_open();
            let _ = self.app.emit("screens", ());
        }
    }

    fn open(&mut self, el: &ActiveEventLoop, id: String, title: String, target: Option<Target>, mut settings: Settings) -> Result<bool, String> {
        // Monitor pelo nome; se não achar, pela posição.
        let monitor = target.as_ref().and_then(|t| {
            let list: Vec<_> = el.available_monitors().collect();
            list.iter()
                .find(|m| t.name.is_some() && m.name() == t.name)
                .or_else(|| list.iter().find(|m| (m.position().x, m.position().y) == t.position))
                .cloned()
        });
        // Já aberto: só move (ou o traz para a frente, se já está no lugar).
        if let Some(s) = self.screens.values().find(|s| s.id == id) {
            let w = s.window.clone();
            w.set_cursor_visible(monitor.is_none());
            match &monitor {
                Some(m) => {
                    if !crate::place::put_on(&w, m) {
                        w.focus_window();
                    }
                }
                None => {
                    w.set_fullscreen(None);
                    let _ = w.request_inner_size(winit::dpi::LogicalSize::new(960.0, 540.0));
                    w.focus_window();
                }
            }
            let _ = s.tx.send(Draw::Settings(settings));
            return Ok(monitor.is_some());
        }
        let mut attrs = Window::default_attributes()
            .with_title(title)
            .with_inner_size(winit::dpi::LogicalSize::new(960.0, 540.0))
            .with_active(false);
        if let Some(m) = &monitor {
            attrs = attrs.with_fullscreen(Some(Fullscreen::Borderless(Some(m.clone()))));
        }
        let window = Arc::new(el.create_window(attrs).map_err(|e| e.to_string())?);
        // Em tela cheia a igreja nunca vê o mouse (pedido do usuário).
        window.set_cursor_visible(monitor.is_none());
        let (gpu, surface) = match &self.gpu {
            Some(g) => {
                let surface = g.instance.create_surface(window.clone()).map_err(|e| format!("superfície: {e}"))?;
                (g.clone(), surface)
            }
            None => {
                let (g, surface) = open_gpu(&self.app, &window)?;
                tracing::info!("telão nativo na placa {}", g.name());
                if g.is_software() {
                    crate::notices::add(
                        &self.app,
                        crate::notices::Level::Warn,
                        "screen",
                        "Telão sem a placa de vídeo",
                        "A placa de vídeo não abriu e o telão está sendo desenhado pelo processador, mais lento. Se der, atualize o driver da placa ou troque a API gráfica em Configurações › Desempenho.",
                        true,
                    );
                }
                self.gpu = Some(g.clone());
                (g, surface)
            }
        };
        settings.dpi = window.scale_factor() as f32;
        let (tx, rx) = mpsc::channel();
        let cams = camera_opener(self.app.clone());
        let win = window.clone();
        // Sempre o que está no ar agora, nunca um estado guardado: com os telões fechados a pausa
        // não chegava aqui, e o vídeo pausado voltava a tocar quando o projetor religava. O que
        // mudar daqui em diante já está na fila (`pass_on`).
        let state = self.app.state::<AppState>().engine.snapshot();
        let (mirror, frames) = mirror_encoder(&id);
        set_mirror(&self.app, &id, Some(frames));
        let thread = std::thread::Builder::new()
            .name(format!("lumen-telão-{id}"))
            .spawn({
                let (app, id) = (self.app.clone(), id.clone());
                move || draw_loop(app, id, win, surface, gpu, settings, cams, state, rx, mirror)
            })
            .map_err(|e| e.to_string())?;
        self.screens.insert(window.id(), Screen { id, window, tx, thread: Some(thread), last_click: None });
        self.sync_open();
        Ok(monitor.is_some())
    }
}

impl ApplicationHandler<Msg> for Handler {
    fn resumed(&mut self, _el: &ActiveEventLoop) {}

    fn user_event(&mut self, el: &ActiveEventLoop, msg: Msg) {
        match msg {
            Msg::Open { id, title, target, settings, reply } => {
                let r = self.open(el, id, title, target, settings);
                let _ = reply.send(r);
            }
            Msg::Close(id) => {
                if let Some(wid) = self.screens.iter().find(|(_, s)| s.id == id).map(|(w, _)| *w) {
                    self.close(wid);
                }
            }
            Msg::State(st) => {
                for s in self.screens.values() {
                    let _ = s.tx.send(Draw::State(st.clone()));
                }
            }
            Msg::Where(reply) => {
                let at = self.screens.values().filter_map(|s| {
                    let m = crate::place::monitor_of(&s.window)?;
                    let at = Place {
                        monitor: Target { name: m.name(), position: (m.position().x, m.position().y) },
                        size: (m.size().width, m.size().height),
                        full: s.window.fullscreen().is_some(),
                    };
                    Some((s.id.clone(), at))
                });
                let _ = reply.send(at.collect());
            }
            Msg::Settings(id, mut set) => {
                if let Some(s) = self.screens.values().find(|s| s.id == id) {
                    set.dpi = s.window.scale_factor() as f32;
                    let _ = s.tx.send(Draw::Settings(set));
                }
            }
        }
    }

    fn window_event(&mut self, _el: &ActiveEventLoop, wid: WindowId, event: WindowEvent) {
        let Some(s) = self.screens.get_mut(&wid) else { return };
        match event {
            WindowEvent::CloseRequested => self.close(wid),
            WindowEvent::Resized(size) => {
                let _ = s.tx.send(Draw::Resize(size.width, size.height));
            }
            WindowEvent::KeyboardInput { event, .. } => {
                if event.state == ElementState::Pressed && event.logical_key == Key::Named(NamedKey::Escape) {
                    self.close(wid);
                }
            }
            WindowEvent::MouseInput { state: ElementState::Pressed, button: MouseButton::Left, .. } => {
                // Duplo clique fecha, como na versão web.
                let now = Instant::now();
                if s.last_click.is_some_and(|t| now - t < Duration::from_millis(450)) {
                    self.close(wid);
                } else {
                    s.last_click = Some(now);
                }
            }
            // Numa janela comum: mostra a dica de como fechar. Em tela cheia nada aparece, e o mouse
            // volta para a tela do operador.
            WindowEvent::CursorMoved { .. } => {
                if s.window.fullscreen().is_none() {
                    let _ = s.tx.send(Draw::Mouse);
                } else {
                    crate::mouse::send_back();
                }
            }
            _ => {}
        }
    }
}

/// Abre a placa de vídeo para a janela: a API escolhida (ou a melhor), depois todas
/// (inclusive OpenGL) e, por fim, o desenho pelo processador.
fn open_gpu(app: &AppHandle, window: &Arc<Window>) -> Result<(Arc<Gpu>, wgpu::Surface<'static>), String> {
    let chosen = backends(app);
    let tries = [(chosen, false), (Some(wgpu::Backends::all()), false), (Some(wgpu::Backends::all()), true)];
    let mut why = String::new();
    for (b, software) in tries {
        let instance = lumen_render::instance_with(b);
        let surface = match instance.create_surface(window.clone()) {
            Ok(s) => s,
            Err(e) => {
                why = format!("superfície: {e}");
                continue;
            }
        };
        match Gpu::with(instance, Some(&surface), software) {
            Ok(g) => return Ok((Arc::new(g), surface)),
            Err(e) => {
                tracing::warn!("placa de vídeo ({b:?}, processador: {software}): {e}");
                why = e.to_string();
            }
        }
    }
    Err(why)
}

/// Câmeras pelo servidor local (celulares e as deste computador).
pub(crate) fn camera_opener(app: AppHandle) -> lumen_render::CameraOpener {
    /// Sem compressão, se a fonte tem (`raw.rs`); senão o JPEG do servidor. O celular pode trocar de
    /// um para o outro no meio.
    struct Feed {
        id: String,
        raw: Option<crate::raw::Reader>,
        jpeg: Option<lumen_server::watch::Receiver<lumen_server::Bytes>>,
    }
    impl lumen_render::FrameSource for Feed {
        fn poll(&mut self) -> Option<lumen_render::Frame> {
            if self.raw.as_ref().is_none_or(|r| r.stale()) {
                self.raw = crate::raw::open(&self.id).filter(|r| !r.stale());
            }
            if let Some(r) = &mut self.raw {
                return r.poll();
            }
            let rx = self.jpeg.as_mut()?;
            if rx.has_changed().unwrap_or(false) {
                let b = rx.borrow_and_update().clone();
                return (!b.is_empty()).then(|| lumen_render::Frame::Jpeg(b.to_vec()));
            }
            None
        }
    }
    Box::new(move |id: &str| {
        let raw = crate::raw::open(id);
        let st = app.state::<AppState>();
        let mut jpeg = st.server.lock().ok().and_then(|s| s.as_ref()?.camera_frames(id));
        if let Some(rx) = &mut jpeg {
            rx.mark_changed();
        }
        if raw.is_none() && jpeg.is_none() {
            return None;
        }
        Some(Box::new(Feed { id: id.into(), raw, jpeg }) as Box<dyn lumen_render::FrameSource>)
    })
}

#[allow(clippy::too_many_arguments)]
fn draw_loop(
    app: AppHandle,
    id: String,
    window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    gpu: Arc<Gpu>,
    settings: Settings,
    cams: lumen_render::CameraOpener,
    state: LiveState,
    rx: mpsc::Receiver<Draw>,
    // Cópias prontas do telão, para comprimir.
    mirror: mpsc::Sender<Vec<u8>>,
) {
    let fullscreen = window.fullscreen().is_some();
    let size = window.inner_size();
    let caps = surface.get_capabilities(&gpu.adapter);
    // Sem sRGB: mistura as cores como o navegador.
    let Some(&first) = caps.formats.first() else {
        tracing::warn!("telão: a placa não desenha nesta janela");
        return;
    };
    let surf_format = caps.formats.iter().copied().find(|f| f.remove_srgb_suffix() == *f).unwrap_or(first);
    let format = surf_format.remove_srgb_suffix();
    let mut config = match surface.get_default_config(&gpu.adapter, size.width.max(1), size.height.max(1)) {
        Some(c) => c,
        None => {
            tracing::warn!("telão: superfície sem configuração");
            return;
        }
    };
    config.format = surf_format;
    if surf_format != format {
        config.view_formats = vec![format];
    }
    config.present_mode = wgpu::PresentMode::Fifo;
    config.desired_maximum_frame_latency = 2;
    config.alpha_mode = wgpu::CompositeAlphaMode::Opaque;
    surface.configure(&gpu.device, &config);

    let mut fps = settings.fps;
    let mut last_frame = std::time::Instant::now();
    let name = window.title();
    tracing::debug!(
        target: "lumen::telao",
        "“{name}” nativo: {}×{}, {:?}, tela cheia: {fullscreen}, limite {fps} q/s, placa {}",
        config.width,
        config.height,
        surf_format,
        gpu.name()
    );
    // Estatística a cada 10 s (só no modo de depuração): quadros, tempo de desenho, falhas.
    let (mut frames, mut lost, mut busy, mut since) = (0u32, 0u32, Duration::ZERO, std::time::Instant::now());
    let mut pace = crate::suggest::Pace::default();
    let mut out = Output::new(gpu.clone(), settings, cams);
    out.resize(config.width, config.height);
    out.set_state(state);
    let mut wake = Wake::Now;
    // Desenhar mesmo sem novidade (o primeiro quadro, ou a janela recusou o anterior).
    let mut force = true;
    loop {
        let timeout = match wake {
            Wake::Now => Duration::ZERO,
            Wake::In(d) => d,
            Wake::Idle => Duration::from_secs(3600),
        };
        let mut msgs = vec![];
        match rx.recv_timeout(timeout) {
            Ok(m) => msgs.push(m),
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => return,
        }
        msgs.extend(rx.try_iter());
        if let Some(rgba) = out.take_mirror() {
            let _ = mirror.send(rgba);
        }
        // Acordou no tempo: sem quadro novo de câmera ou vídeo nem animação, não redesenha.
        if msgs.is_empty() && !force {
            if let Some(d) = out.idle() {
                wake = Wake::In(d);
                continue;
            }
        }
        for m in msgs {
            match m {
                Draw::Stop => {
                    tracing::debug!(target: "lumen::telao", "“{name}” nativo fechado");
                    crate::suggest::telao(&app, &id, &name, false);
                    return;
                }
                Draw::State(st) => out.set_state(st),
                Draw::Settings(s) => {
                    tracing::debug!(target: "lumen::telao", "“{name}”: configurações novas ({} q/s)", s.fps);
                    fps = s.fps;
                    out.set_settings(s)
                }
                Draw::Resize(w, h) => {
                    if w > 0 && h > 0 {
                        tracing::debug!(target: "lumen::telao", "“{name}”: novo tamanho {w}×{h}");
                        config.width = w;
                        config.height = h;
                        surface.configure(&gpu.device, &config);
                        out.resize(w, h);
                    }
                }
                Draw::Mouse => out.mouse_moved(),
            }
        }
        let frame = match surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(f) | wgpu::CurrentSurfaceTexture::Suboptimal(f) => f,
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                lost += 1;
                force = true;
                surface.configure(&gpu.device, &config);
                wake = Wake::In(Duration::from_millis(16));
                continue;
            }
            other => {
                lost += 1;
                force = true;
                tracing::trace!(target: "lumen::telao", "“{name}”: sem quadro ({other:?})");
                wake = Wake::In(Duration::from_millis(100));
                continue;
            }
        };
        force = false;
        let drawing = std::time::Instant::now();
        let view = frame.texture.create_view(&wgpu::TextureViewDescriptor { format: Some(format), ..Default::default() });
        wake = out.render(&view, format);
        window.pre_present_notify();
        gpu.queue.present(frame);
        frames += 1;
        busy += drawing.elapsed();
        if since.elapsed() >= Duration::from_secs(10) {
            let ms = busy.as_secs_f64() * 1000.0 / frames.max(1) as f64;
            tracing::debug!(
                target: "lumen::telao",
                "“{name}”: {frames} quadros em {:.0} s, desenho médio {ms:.1} ms, {lost} falhas de superfície",
                since.elapsed().as_secs_f64()
            );
            if let Some(slow) = pace.window(frames, ms, fps.into()) {
                crate::suggest::telao(&app, &id, &name, slow);
            }
            (frames, lost, busy, since) = (0, 0, Duration::ZERO, std::time::Instant::now());
        }
        // Limite de quadros por segundo (Desempenho e rede › Taxa de quadros).
        if fps > 0 {
            let min = Duration::from_secs_f64(1.0 / fps as f64);
            let next = min.saturating_sub(last_frame.elapsed());
            wake = match wake {
                Wake::Now => Wake::In(next),
                Wake::In(d) => Wake::In(d.max(next)),
                Wake::Idle => Wake::Idle,
            };
        }
        last_frame = std::time::Instant::now();
    }
}

/// Repassa cada estado novo aos telões nativos.
pub fn forward_states(app: &AppHandle) {
    let app = app.clone();
    let rx = app.state::<AppState>().engine.subscribe();
    tauri::async_runtime::spawn(pass_on(rx, move |st| {
        app.state::<Native>().send(Msg::State(st));
    }));
}

/// Todo estado novo, sem olhar se há telão aberto: o que mudasse enquanto um telão abre se perderia.
async fn pass_on(mut rx: lumen_server::watch::Receiver<LiveState>, send: impl Fn(LiveState)) {
    while rx.changed().await.is_ok() {
        let st = rx.borrow_and_update().clone();
        send(st);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lumen_core::engine::Command;
    use lumen_core::{Db, Engine, MediaKind};

    /// Projetor desligado, a pessoa pausa o vídeo e o projetor volta: o telão começa pausado.
    #[test]
    fn what_changes_with_every_screen_closed_is_not_lost() {
        let e = Engine::new(Db::open_in_memory().unwrap());
        let id = e.db().add_media(MediaKind::Video, "Vídeo", "v.mp4", 1, false).unwrap().id;
        let (tx, seen) = mpsc::channel();
        let rx = e.subscribe();
        std::thread::spawn(move || tauri::async_runtime::block_on(pass_on(rx, move |st| drop(tx.send(st)))));
        e.apply(Command::AddMedia { media_id: id, adhoc: false }).unwrap();
        let item = e.snapshot().service.items[0].id;
        e.apply(Command::GoLive { item, slide: 0 }).unwrap();
        e.apply(Command::MediaPause { audio: false }).unwrap();
        // O telão que abre agora parte daqui (`Handler::open`)...
        assert!(e.snapshot().live_media.is_some() && !e.snapshot().playback.playing);
        // ...e a última mudança também foi mandada, sem nenhum telão aberto.
        let want = e.snapshot().revision;
        let last = std::iter::from_fn(|| seen.recv_timeout(Duration::from_secs(5)).ok()).find(|s| s.revision == want);
        assert!(!last.expect("a pausa não foi mandada").playback.playing);
    }
}
