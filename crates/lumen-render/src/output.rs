//! O telão: monta as camadas a partir do estado ao vivo, igual ao
//! `SlideView` da interface web (mesmas medidas, no quadro 1920×1080).
//!
//! Pilha, de baixo para cima:
//!   papel de parede (ou o fundo da Bíblia) e logo (F3)
//!   câmera ou foto/vídeo, texto (slide em imagem, letra, Bíblia) e
//!   interativos (contagem, quiz, sorteio), na ordem de `LiveState::stack`:
//!   o último colocado no ar fica por cima. Texto por cima de algo ganha véu.
//!   relógio
//!   dica "Fechar telão" quando o mouse mexe (só com o telão numa janela comum)
//!
//! Na saída que segue as cenas, isso tudo é a camada "Projeção" da cena no ar
//! (desenhada numa textura e encaixada na caixa dela), e as outras camadas
//! (câmeras, legenda, nome, logo, fundo) vêm de `scene.rs`, iguais ao
//! `SceneRender` da interface web.

mod scene;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use lumen_core::interactive::{Interactive, Quiz, Showing, StepKind};
use lumen_core::model::{Background, FooterKind, Layer, LiveState, MediaRef, OutputMode, Playback, Slide, Transition};
use lumen_core::style::{TextAlign, TextPosition, TextStyle};
use lumen_core::MediaKind;
use lumen_core::stage::{OutputConfig, OutputLayers};

use crate::gpu::{fit, Compositor, Draw, Fill, Gpu, Plane, Tex, YuvTex};
use crate::mpv::{self, Player, PlayerOptions};
use crate::paint::{hex, rgba, Canvas};
use crate::text::{Shadow, Style};
use cosmic_text::Align;
use crate::mirror::Mirror;
use crate::{H, W};

/// Com câmera ou vídeo na tela, de quanto em quanto tempo olhar se chegou quadro novo (só olha,
/// não desenha).
const LOOK: Duration = Duration::from_millis(4);

/// Um quadro de câmera.
pub enum Frame {
    /// Webcam e celular.
    Jpeg(Vec<u8>),
    /// Tela, janela e navegador deste computador: sem compressão.
    Raw(Arc<lumen_frames::Raw>),
}

/// Quadros de uma câmera.
pub trait FrameSource: Send {
    /// Quadro novo desde a última chamada.
    fn poll(&mut self) -> Option<Frame>;
}

/// Abre a câmera pelo id (celular ou deste computador).
pub type CameraOpener = Box<dyn Fn(&str) -> Option<Box<dyn FrameSource>> + Send>;

/// O que o telão precisa saber além do estado ao vivo.
#[derive(Debug, Clone)]
pub struct Settings {
    pub cfg: OutputConfig,
    /// Fade entre slides (desligado no modo leve).
    pub transitions: bool,
    /// Sombra no texto.
    pub text_effects: bool,
    /// Fundos em vídeo animados.
    pub video_backgrounds: bool,
    pub hw_decode: bool,
    /// Resolução máxima das camadas (`None` = a da tela).
    pub max_height: Option<u32>,
    /// Nome da igreja (tela de logo).
    pub church: String,
    pub media_dir: PathBuf,
    /// Toca o som do vídeo (só o telão principal).
    pub audible: bool,
    /// Aparelho de som (Configurações › Vídeos e imagens); `None` = o padrão.
    pub audio_device: Option<String>,
    /// Começo suave do som do vídeo, em ms (0 = na hora).
    pub sound_fade_ms: u16,
    /// Volume do vídeo na saída deste telão (tela de Som), em %. 0 = não sai por ela.
    pub sound_volume: u8,
    /// Endereço da votação do quiz (QR no telão).
    pub quiz_url: Option<String>,
    /// O link público está sendo criado: a sala de espera mostra "Preparando o link…" no lugar
    /// do QR (sem `quiz_url`).
    pub quiz_preparing: bool,
    /// Escala da tela do sistema (para a dica "Fechar" ter tamanho normal).
    pub dpi: f32,
    /// Como o texto aparece (Configurações › Texto e slides).
    pub text: TextStyle,
    /// Quadros por segundo no máximo (0 = os do monitor).
    pub fps: u16,
    /// Vídeo que não repete fica no último quadro ao terminar.
    pub end_hold: bool,
    /// Cópia para a prévia da janela do operador: quadros por segundo no máximo (0 = sem cópia).
    pub mirror_fps: u8,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            cfg: OutputConfig::default(),
            transitions: true,
            text_effects: true,
            video_backgrounds: true,
            hw_decode: true,
            max_height: None,
            church: String::new(),
            media_dir: PathBuf::new(),
            audible: false,
            audio_device: None,
            sound_fade_ms: 0,
            sound_volume: 100,
            quiz_url: None,
            quiz_preparing: false,
            dpi: 1.0,
            text: TextStyle::default(),
            fps: 0,
            end_hold: false,
            mirror_fps: 0,
        }
    }
}

/// Quando desenhar de novo.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Wake {
    /// Há animação, vídeo ou câmera: no próximo quadro.
    Now,
    In(Duration),
    /// Nada muda até chegar estado novo.
    Idle,
}

// ---------- Transições (fade) ----------

struct Fade {
    key: String,
    born: Instant,
    dying: Option<Instant>,
    dur: Duration,
}

/// Uma camada que troca com fade: a nova entra enquanto a antiga sai.
#[derive(Default)]
struct Fader {
    list: Vec<Fade>,
}

impl Fader {
    fn set(&mut self, key: Option<String>, now: Instant, dur: Duration) {
        let alive = self.list.iter().rev().find(|f| f.dying.is_none()).map(|f| f.key.clone());
        if alive == key {
            return;
        }
        if dur.is_zero() {
            self.list.clear();
        }
        for f in self.list.iter_mut().filter(|f| f.dying.is_none()) {
            f.dying = Some(now);
            f.dur = dur;
        }
        if let Some(key) = key {
            let born = if dur.is_zero() { now.checked_sub(Duration::from_secs(1)).unwrap_or(now) } else { now };
            self.list.push(Fade { key, born, dying: None, dur });
        }
    }

    /// Camadas visíveis com a opacidade de agora.
    fn items(&mut self, now: Instant) -> Vec<(String, f32)> {
        let op = |f: &Fade| {
            let d = f.dur.as_secs_f32().max(0.0001);
            let inn = ((now - f.born).as_secs_f32() / d).clamp(0.0, 1.0);
            let out = f.dying.map(|t| 1.0 - ((now - t).as_secs_f32() / d).clamp(0.0, 1.0)).unwrap_or(1.0);
            inn.min(out)
        };
        self.list.retain(|f| f.dying.is_none_or(|t| now - t < f.dur));
        self.list.iter().map(|f| (f.key.clone(), op(f))).collect()
    }

    fn animating(&self, now: Instant) -> bool {
        self.list.iter().any(|f| f.dying.is_some() || now - f.born < f.dur)
    }

    fn keys(&self) -> impl Iterator<Item = &str> {
        self.list.iter().map(|f| f.key.as_str())
    }
}

// ---------- Imagens (carregadas fora da thread de desenho) ----------

struct Decoded {
    key: String,
    w: u32,
    h: u32,
    rgba: Vec<u8>,
}

struct ImageJob {
    key: String,
    path: PathBuf,
    max: (u32, u32),
    /// Quartos de volta no sentido horário (foto de fundo das cenas).
    turn: u8,
}

/// Abre a imagem em pé: foto de celular vem deitada, com a posição certa anotada (EXIF).
/// O navegador já faz isso sozinho.
fn open_upright(path: &Path) -> image::ImageResult<image::DynamicImage> {
    use image::ImageDecoder;
    let mut dec = image::ImageReader::open(path)?.with_guessed_format()?.into_decoder()?;
    let orientation = dec.orientation().unwrap_or(image::metadata::Orientation::NoTransforms);
    let mut img = image::DynamicImage::from_decoder(dec)?;
    img.apply_orientation(orientation);
    Ok(img)
}

struct Images {
    tx: mpsc::Sender<ImageJob>,
    rx: mpsc::Receiver<Decoded>,
    ready: HashMap<String, Arc<Tex>>,
    pending: std::collections::HashSet<String>,
}

impl Images {
    fn new() -> Self {
        let (tx, jobs) = mpsc::channel::<ImageJob>();
        let (done, rx) = mpsc::channel();
        std::thread::Builder::new()
            .name("lumen-imagens".into())
            .spawn(move || {
                for ImageJob { key, path, max: (mw, mh), turn } in jobs {
                    let out = match open_upright(&path) {
                        Ok(img) => {
                            // Reduz para o tamanho da tela (fotos de celular são enormes).
                            let img = if img.width() > mw || img.height() > mh {
                                img.resize(mw, mh, image::imageops::FilterType::Triangle)
                            } else {
                                img
                            };
                            let img = match turn % 4 {
                                1 => img.rotate90(),
                                2 => img.rotate180(),
                                3 => img.rotate270(),
                                _ => img,
                            };
                            let mut rgba = img.to_rgba8();
                            premultiply(&mut rgba);
                            Decoded { key, w: rgba.width(), h: rgba.height(), rgba: rgba.into_raw() }
                        }
                        Err(e) => {
                            tracing::warn!("imagem {}: {e}", path.display());
                            Decoded { key, w: 1, h: 1, rgba: vec![0; 4] }
                        }
                    };
                    if done.send(out).is_err() {
                        break;
                    }
                }
            })
            .expect("thread de imagens");
        Self { tx, rx, ready: HashMap::new(), pending: Default::default() }
    }

    /// A textura, se já carregada (senão pede e devolve `None`).
    fn get(&mut self, path: &Path, max: (u32, u32)) -> Option<Arc<Tex>> {
        self.get_turned(path, max, 0)
    }

    /// Chave da imagem girada `turn` quartos de volta (a mesma foto em pé e girada são duas).
    fn key(path: &Path, turn: u8) -> String {
        let p = path.to_string_lossy();
        if turn == 0 { p.to_string() } else { format!("{p}\u{0}{turn}") }
    }

    fn get_turned(&mut self, path: &Path, max: (u32, u32), turn: u8) -> Option<Arc<Tex>> {
        let key = Self::key(path, turn);
        if let Some(t) = self.ready.get(&key) {
            return Some(t.clone());
        }
        if self.pending.insert(key.clone()) {
            let _ = self.tx.send(ImageJob { key, path: path.to_path_buf(), max, turn });
        }
        None
    }

    fn collect(&mut self, gpu: &Gpu) -> bool {
        let mut any = false;
        while let Ok(d) = self.rx.try_recv() {
            self.pending.remove(&d.key);
            self.ready.insert(d.key, Arc::new(Tex::from_rgba(gpu, d.w, d.h, &d.rgba)));
            any = true;
        }
        any
    }

    fn waiting(&self) -> bool {
        !self.pending.is_empty()
    }

    /// Esquece as que não estão em uso.
    fn keep(&mut self, used: &std::collections::HashSet<String>) {
        if self.ready.len() > 12 {
            self.ready.retain(|k, _| used.contains(k));
        }
    }
}

fn premultiply(img: &mut image::RgbaImage) {
    for p in img.pixels_mut() {
        let a = p[3] as u32;
        if a < 255 {
            for k in 0..3 {
                p[k] = (p[k] as u32 * a / 255) as u8;
            }
        }
    }
}

// ---------- Vídeo ----------

struct Video {
    player: Player,
    /// Uma textura por arquivo: a do vídeo que sai continua com o último quadro.
    tex: Option<Arc<Tex>>,
    /// Vídeo girado (celular em pé): o quadro como veio; `tex` é ele já em pé.
    raw: Option<Tex>,
    file: String,
    follow: crate::sound::Follow,
}

impl Video {
    fn new(api: Arc<mpv::Api>, audio: bool, hwdec: bool, device: Option<String>) -> Option<Self> {
        match Player::new(api, &PlayerOptions { audio, hwdec, video: true, device }) {
            Ok(player) => Some(Self { player, tex: None, raw: None, file: String::new(), follow: Default::default() }),
            Err(e) => {
                tracing::warn!("player de vídeo: {e}");
                None
            }
        }
    }

    /// Abre em `start_ms` (`sound::start_ms`: onde o vídeo deveria estar agora).
    fn open(&mut self, path: &str, looped: bool, start_ms: u64) {
        if self.file != path {
            if let Err(e) = self.player.load_at(path, looped, start_ms) {
                tracing::warn!("{e}");
            }
            self.file = path.to_string();
            self.tex = None;
            self.follow.reset();
            self.follow.remote = path.starts_with("http://");
        }
    }

    /// Acerta play/pausa/posição com o estado ao vivo.
    fn sync(&mut self, pb: &Playback, looped: bool, duration_ms: u64, audible: bool, now_ms: u64) {
        self.follow.apply(&mut self.player, pb, looped, duration_ms, audible, now_ms);
    }

    /// Quadro novo vai para a textura.
    fn frame(&mut self, gpu: &Gpu, max: (u32, u32)) -> bool {
        if !self.player.render(max) {
            return false;
        }
        let (fw, fh) = (self.player.frame_w, self.player.frame_h);
        let turn = self.player.turn();
        let (w, h) = if turn % 2 == 1 { (fh, fw) } else { (fw, fh) };
        if self.tex.is_none() {
            tracing::info!(
                "vídeo {}: {}×{} (girado {}°), decodificação {}",
                self.file.rsplit(['/', '\\']).next().unwrap_or(""),
                w,
                h,
                turn as u32 * 90,
                self.player.get_string("hwdec-current").filter(|h| !h.is_empty() && h != "no").unwrap_or_else(|| "na CPU".into())
            );
        }
        let tex = match &self.tex {
            Some(t) if t.w == w && t.h == h => t.clone(),
            _ => {
                let t = Arc::new(Tex::new(gpu, w, h));
                self.tex = Some(t.clone());
                t
            }
        };
        if turn == 0 {
            self.raw = None;
            tex.upload(gpu, self.player.frame(), self.player.stride);
        } else {
            let raw = match self.raw.take() {
                Some(t) if t.w == fw && t.h == fh => t,
                _ => Tex::new(gpu, fw, fh),
            };
            raw.upload(gpu, self.player.frame(), self.player.stride);
            gpu.turn(&raw, &tex, turn);
            self.raw = Some(raw);
        }
        true
    }

    fn stop(&mut self) {
        self.player.stop();
        self.file.clear();
        self.tex = None;
        self.raw = None;
    }
}

// ---------- Câmera ----------

struct Cam {
    src: Box<dyn FrameSource>,
    /// Quadro que chegou e ainda não foi para a tela.
    next: Option<Frame>,
    yuv: Option<YuvTex>,
    tex: Option<Arc<Tex>>,
    /// Apareceu neste quadro (senão fecha no fim dele).
    used: bool,
}

/// Quadro de câmera decodificado.
enum CamFrame {
    /// Os três planos do JPEG (Y, Cb, Cr): a cor vira RGB na placa de vídeo.
    Yuv { w: u32, h: u32, planes: Vec<(u32, u32, usize, Vec<u8>)> },
    /// Outro formato (cinza, CMYK): já em RGBA.
    Rgba { w: u32, h: u32, data: Vec<u8> },
}

/// Decodifica um quadro de câmera. Como no OBS: o processador só tira os planos do JPEG,
/// sem converter a cor (metade do trabalho de antes).
fn decode_camera(jpeg: &[u8]) -> Option<CamFrame> {
    use zune_core::bytestream::ZCursor;
    use zune_core::colorspace::ColorSpace;
    let mut d = zune_jpeg::JpegDecoder::new(ZCursor::new(jpeg));
    if d.decode_headers().is_ok() && d.input_colorspace() == Some(ColorSpace::YCbCr) {
        let mut raw = d.raw_output();
        if let (Some(layout), Some(3)) = (raw.layout(), raw.num_components()) {
            let mut bufs: Vec<Vec<u8>> = (0..3).map(|i| vec![0; layout[i].byte_size]).collect();
            let ok = {
                let mut planes: Vec<&mut [u8]> = bufs.iter_mut().map(Vec::as_mut_slice).collect();
                raw.decode_into_planes(&mut planes).is_ok()
            };
            if ok && layout[0].width > 0 && layout[0].height > 0 {
                let planes = bufs
                    .into_iter()
                    .enumerate()
                    .map(|(i, b)| (layout[i].width as u32, layout[i].height as u32, layout[i].stride, b))
                    .collect();
                return Some(CamFrame::Yuv { w: layout[0].width as u32, h: layout[0].height as u32, planes });
            }
        }
    }
    let img = image::load_from_memory(jpeg).ok()?.to_rgba8();
    Some(CamFrame::Rgba { w: img.width(), h: img.height(), data: img.into_raw() })
}

fn sooner(w: Wake, cur: &mut Wake) {
    *cur = match (*cur, w) {
        (Wake::Now, _) | (_, Wake::Now) => Wake::Now,
        (Wake::In(a), Wake::In(b)) => Wake::In(a.min(b)),
        (Wake::Idle, x) | (x, Wake::Idle) => x,
    };
}

// ---------- O telão ----------

pub struct Output {
    comp: Compositor,
    set: Settings,
    st: Option<Arc<LiveState>>,
    cams: CameraOpener,
    /// Tamanho da janela (pixels) e escala física das camadas.
    size: (u32, u32),
    s: f32,
    images: Images,
    mpv: Option<Arc<mpv::Api>>,
    video: Option<Video>,
    bg_video: Option<Video>,
    /// O player não abriu: espera antes de tentar de novo.
    video_failed: Option<Instant>,
    /// Câmeras abertas (a da projeção e as das cenas), pelo id.
    cams_live: HashMap<String, Cam>,
    /// Cenas (saída que segue as cenas): ver `scene.rs`.
    scene: scene::SceneState,
    /// Este quadro é de uma cena (a projeção fica sem margem de segurança).
    scene_mode: bool,
    /// Texturas das camadas desenhadas na CPU, por conteúdo.
    layers: HashMap<String, Arc<Tex>>,
    /// Textura de cada mídia que está na tela (para o fade de saída).
    media_tex: HashMap<String, (Arc<Tex>, bool)>,
    f_cam: Fader,
    f_media: Fader,
    f_logo: Fader,
    f_slideimg: Fader,
    f_text: Fader,
    f_it: Fader,
    hint_until: Option<Instant>,
    /// Quando algo além da câmera e do vídeo pede outro desenho (`None` = não pede).
    due: Option<Instant>,
    /// O que está na tela e traz quadros novos: câmera, vídeo e vídeo do papel de parede.
    look_cam: bool,
    look_video: bool,
    look_bg: bool,
    /// Cópia pequena para a prévia da janela do operador.
    mirror: Option<Mirror>,
}

/// Uma camada desenhada na CPU, identificada pelo conteúdo.
enum Cpu<'a> {
    Text { slide: &'a Slide, scrim: bool },
    Logo,
    Clock(String),
    Note,
    Interactive(Box<ItView>),
    Hint(String),
}

impl Output {
    pub fn new(gpu: Arc<Gpu>, set: Settings, cams: CameraOpener) -> Self {
        let mirror = (set.mirror_fps > 0).then(|| Mirror::new(gpu.clone(), set.mirror_fps));
        Self {
            comp: Compositor::new(gpu),
            set,
            st: None,
            cams,
            size: (W, H),
            s: 1.0,
            images: Images::new(),
            mpv: mpv::api(),
            video: None,
            bg_video: None,
            video_failed: None,
            cams_live: HashMap::new(),
            scene: Default::default(),
            scene_mode: false,
            layers: HashMap::new(),
            media_tex: HashMap::new(),
            f_cam: Fader::default(),
            f_media: Fader::default(),
            f_logo: Fader::default(),
            f_slideimg: Fader::default(),
            f_text: Fader::default(),
            f_it: Fader::default(),
            hint_until: None,
            due: None,
            look_cam: false,
            look_video: false,
            look_bg: false,
            mirror,
        }
    }

    /// Há libmpv (vídeo nativo)?
    pub fn has_video(&self) -> bool {
        self.mpv.is_some()
    }

    pub fn set_state(&mut self, st: LiveState) {
        self.st = Some(Arc::new(st));
    }

    pub fn set_settings(&mut self, set: Settings) {
        let reset = set.hw_decode != self.set.hw_decode || set.audible != self.set.audible || set.audio_device != self.set.audio_device;
        let rescale = set.max_height != self.set.max_height;
        self.set = set;
        self.set_mirror(self.set.mirror_fps);
        if reset {
            self.video = None;
            self.bg_video = None;
        }
        if rescale {
            self.resize(self.size.0, self.size.1);
        }
        self.layers.clear();
    }

    pub fn resize(&mut self, w: u32, h: u32) {
        self.size = (w.max(1), h.max(1));
        let mut s = (w as f32 / W as f32).min(h as f32 / H as f32);
        if let Some(mh) = self.set.max_height {
            s = s.min(mh as f32 / H as f32);
        }
        let s = (s * 100.0).round() / 100.0;
        if (s - self.s).abs() > 0.001 {
            self.s = s.max(0.1);
            self.layers.clear();
            self.images.ready.clear();
        }
    }

    /// O mouse mexeu: mostra a dica de como fechar por 3 s.
    pub fn mouse_moved(&mut self) {
        self.hint_until = Some(Instant::now() + Duration::from_secs(3));
    }

    pub fn hint_visible(&self) -> bool {
        self.hint_until.is_some_and(|t| Instant::now() < t)
    }

    fn phys(&self) -> (u32, u32) {
        ((W as f32 * self.s).round() as u32, (H as f32 * self.s).round() as u32)
    }

    /// Desenha o quadro em `target`.
    pub fn render(&mut self, target: &wgpu::TextureView, format: wgpu::TextureFormat) -> Wake {
        let (draws, mut wake) = self.frame();
        let (w, h) = self.size;
        self.comp.render(target, format, w, h, &draws);
        if let Some(m) = &mut self.mirror {
            let now = Instant::now();
            m.drew(&draws, now);
            if let Some(d) = m.due(now) {
                sooner(Wake::In(d), &mut wake);
            }
        }
        wake
    }

    /// Desenha direto numa cópia, sem janela (a tela de um celular).
    pub fn render_to(&mut self, copy: &mut Mirror) -> Wake {
        let (draws, wake) = self.frame();
        copy.drew(&draws, Instant::now());
        wake
    }

    /// Liga a cópia para a prévia da janela, no máximo a `fps` por segundo (0 = desliga).
    fn set_mirror(&mut self, fps: u8) {
        match (&mut self.mirror, fps) {
            (m, 0) => *m = None,
            (Some(m), _) => m.set_fps(fps),
            (m, _) => *m = Some(Mirror::new(self.comp.gpu().clone(), fps)),
        }
    }

    /// Cópia do telão que ficou pronta (RGBA, `MIRROR_W` × `MIRROR_H`).
    pub fn take_mirror(&mut self) -> Option<Vec<u8>> {
        self.mirror.as_mut()?.take()
    }

    /// Acordou no tempo: há algo novo para desenhar? `Some(espera)` = nada mudou, olhe de novo
    /// depois disso. Assim a câmera e o vídeo andam cada um no seu passo, sem redesenhar à toa.
    pub fn idle(&mut self) -> Option<Duration> {
        let now = Instant::now();
        let mut wait = Duration::from_secs(3600);
        if let Some(d) = self.due {
            wait = d.saturating_duration_since(now);
            if wait.is_zero() {
                return None;
            }
        }
        if let Some(m) = &self.mirror {
            if m.wants_draw(now) {
                return None;
            }
            wait = wait.min(m.due(now).unwrap_or(wait));
        }
        if self.look_cam {
            for c in self.cams_live.values_mut() {
                if let Some(f) = c.src.poll() {
                    c.next = Some(f);
                }
                if c.next.is_some() {
                    return None;
                }
            }
            wait = wait.min(LOOK);
        }
        for (look, v) in [(self.look_video, &mut self.video), (self.look_bg, &mut self.bg_video)] {
            if let Some(v) = v.as_mut().filter(|_| look) {
                match v.player.ready_in() {
                    Some(d) if d.is_zero() => return None,
                    Some(d) => wait = wait.min(d),
                    None => wait = wait.min(LOOK),
                }
            }
        }
        Some(wait)
    }

    /// Desenha fora da tela e devolve os pixels (testes).
    pub fn render_rgba(&mut self) -> Vec<u8> {
        let (draws, _) = self.frame();
        let (w, h) = self.size;
        self.comp.render_to_rgba(w, h, &draws)
    }

    /// Monta as camadas de agora: a projeção ou, na saída que segue as cenas, a cena no ar.
    pub fn frame(&mut self) -> (Vec<Draw>, Wake) {
        let now = Instant::now();
        let now_ms = lumen_core::engine::now_ms();
        let Some(st) = self.st.clone() else {
            return (vec![], Wake::Idle);
        };
        for c in self.cams_live.values_mut() {
            c.used = false;
        }
        (self.look_cam, self.look_video, self.look_bg) = (false, false, false);
        self.due = None;
        let bus = (self.set.cfg.scenes && st.scene_set.on).then(|| scene::bus_of(&st, &self.set.cfg.id));
        self.scene_mode = bus.is_some();
        // A projeção roda sempre, mesmo fora da cena no ar: o vídeo continua tocando (e o som).
        let (proj, mut wake) = self.projection(&st, now, now_ms);
        let mut draws = match &bus {
            Some(bus) => self.scene_draws(&st, bus, proj, now, &mut wake),
            None => proj,
        };

        // ----- dica para fechar -----
        if self.hint_visible() {
            let cfg = &self.set.cfg;
            let name = if cfg.name.is_empty() { "telão".to_string() } else { cfg.name.clone() };
            self.cpu_layer(Cpu::Hint(name), 1.0, &mut draws);
            sooner(Wake::In(self.hint_until.unwrap().saturating_duration_since(now) + Duration::from_millis(20)), &mut wake);
        }
        self.cams_live.retain(|_, c| c.used);
        // Conta do começo do quadro: o tempo de desenhar não atrasa o próximo.
        self.due = match wake {
            Wake::Now => Some(now),
            Wake::In(d) => Some(now + d),
            Wake::Idle => None,
        };
        if self.look_cam || self.look_video || self.look_bg {
            sooner(Wake::In(LOOK), &mut wake);
        }
        (draws, wake)
    }

    /// A câmera `id` com o quadro mais novo (abre se preciso).
    fn camera(&mut self, id: &str) -> Option<Arc<Tex>> {
        if !self.cams_live.contains_key(id) {
            let src = (self.cams)(id)?;
            self.cams_live.insert(id.to_string(), Cam { src, next: None, yuv: None, tex: None, used: true });
        }
        let gpu = self.comp.gpu().clone();
        let c = self.cams_live.get_mut(id)?;
        c.used = true;
        if let Some(frame) = c.src.poll().or_else(|| c.next.take()) {
            c.next = None;
            let target = |c: &mut Cam, w: u32, h: u32| match &c.tex {
                Some(t) if t.w == w && t.h == h && !t.bgra => t.clone(),
                _ => Arc::new(Tex::new(&gpu, w, h)),
            };
            let jpeg = match frame {
                Frame::Raw(f) => {
                    let max = gpu.device.limits().max_texture_dimension_2d;
                    if f.w == 0 || f.h == 0 || f.w > max || f.h > max {
                        return c.tex.clone();
                    }
                    let t = match &c.tex {
                        Some(t) if t.w == f.w && t.h == f.h && t.bgra => t.clone(),
                        _ => Arc::new(Tex::new_bgra(&gpu, f.w, f.h)),
                    };
                    t.upload(&gpu, f.pixels(), f.stride);
                    c.tex = Some(t.clone());
                    return Some(t);
                }
                Frame::Jpeg(j) => j,
            };
            match decode_camera(&jpeg) {
                Some(CamFrame::Yuv { w, h, planes }) => {
                    let sizes = [(planes[0].0, planes[0].1), (planes[1].0, planes[1].1), (planes[2].0, planes[2].1)];
                    if c.yuv.as_ref().is_none_or(|y| y.sizes() != sizes) {
                        c.yuv = Some(YuvTex::new(&gpu, sizes));
                    }
                    let p = |i: usize| Plane { w: planes[i].0, h: planes[i].1, stride: planes[i].2, data: &planes[i].3 };
                    let yuv = c.yuv.as_ref().unwrap();
                    yuv.upload(&gpu, &[p(0), p(1), p(2)]);
                    let t = target(c, w, h);
                    gpu.yuv_to_rgba(c.yuv.as_ref().unwrap(), &t);
                    c.tex = Some(t);
                }
                Some(CamFrame::Rgba { w, h, data }) => {
                    let t = target(c, w, h);
                    t.upload(&gpu, &data, w as usize * 4);
                    c.tex = Some(t);
                }
                None => {}
            }
        }
        c.tex.clone()
    }

    /// O último quadro de uma câmera já aberta, sem pedir outro (a que está saindo no fade).
    fn camera_last(&mut self, id: &str) -> Option<Arc<Tex>> {
        let c = self.cams_live.get_mut(id)?;
        c.used = true;
        c.tex.clone()
    }

    /// Margem de segurança: dentro de uma cena, nenhuma (como o `SceneRender`).
    fn safe_margin(&self) -> f32 {
        if self.scene_mode {
            0.0
        } else {
            self.set.cfg.safe_margin as f32
        }
    }

    /// O que o telão projeta (a projeção; numa cena, a camada "Projeção").
    fn projection(&mut self, st: &Arc<LiveState>, now: Instant, now_ms: u64) -> (Vec<Draw>, Wake) {
        let gpu = self.comp.gpu().clone();
        let images_arrived = self.images.collect(&gpu);
        let mut draws: Vec<Draw> = vec![];
        let mut wake = Wake::Idle;
        let st = st.clone();
        let cfg = self.set.cfg.clone();
        let l: OutputLayers = cfg.layers;
        let mode = st.mode;
        let animate = st.transition == Transition::Fade && self.set.transitions;
        let dur = if animate { Duration::from_millis(st.transition_ms.into()) } else { Duration::ZERO };
        let phys = self.phys();
        let mut used_images = std::collections::HashSet::new();

        // Texto no ar e o fundo próprio dele (versículo: o da Bíblia; música e texto: o das letras,
        // se ligado) no lugar do papel de parede, da foto/vídeo e do interativo. Igual ao SlideView.
        let slide = st.live_slide.clone();
        let show_text = l.text && mode == OutputMode::Normal && slide.as_ref().is_some_and(|s| !s.text.trim().is_empty());

        // ----- o que está no ar -----
        let normalish = matches!(mode, OutputMode::Normal | OutputMode::Clear);
        let visual: Option<MediaRef> = st.live_media.clone().filter(|m| m.kind != MediaKind::Audio && st.live_camera.is_none());
        let pb = st.playback;
        let ended = !self.set.end_hold && visual.as_ref().is_some_and(|m| {
            m.kind == MediaKind::Video && !m.looped && m.duration_ms > 0 && pb.playing && pb.position_at(now_ms) >= m.duration_ms
        });
        // Foto, vídeo ou câmera colocados depois do versículo ficam por cima dele.
        let media_on_air = l.media && normalish && (st.live_camera.is_some() || (visual.is_some() && !ended));
        let verse = slide.as_ref().is_some_and(|s| s.footer_kind == FooterKind::Reference);
        let own_bg = show_text
            && slide.as_ref().is_some_and(|s| s.image.is_none())
            && (verse || self.set.text.text_background_on)
            && !(media_on_air && st.above(Layer::Media, Layer::Text));
        let camera = st.live_camera.clone().filter(|_| l.media && normalish && !own_bg);
        let show_media = l.media && normalish && visual.is_some() && !ended && !own_bg;
        let is_loop_bg = visual.as_ref().is_some_and(|v| v.kind == MediaKind::Video && v.looped && pb.muted);
        let play_video = visual.as_ref().is_some_and(|v| v.kind == MediaKind::Video) && !(is_loop_bg && !self.set.video_backgrounds);

        // Fim de cada grupo em `draws`, para montar na ordem da pilha no fim.
        let mut wall_end = 0;
        if mode != OutputMode::Black {
            // papel de parede
            if l.media {
                let bg = if own_bg { text_background(&self.set.text, verse) } else { st.wallpaper.clone() };
                self.wallpaper(&bg, &mut draws, &mut used_images, &mut wake, phys);
            }
            wall_end = draws.len();
            // câmera
            self.f_cam.set(camera.as_ref().map(|c| format!("cam:{c}")), now, dur);
            if let Some(id) = &camera {
                self.camera(id);
                self.look_cam = true;
            }
            for (key, op) in self.f_cam.items(now) {
                let tex = key.strip_prefix("cam:").and_then(|id| self.camera_last(id));
                draws.push(Draw::full(Fill::Solid([0, 0, 0, 255]), op));
                if let Some(t) = tex {
                    let (r, uv) = fit([0.0, 0.0, W as f32, H as f32], t.w, t.h, false);
                    draws.push(Draw::at(r, Fill::Tex { tex: t, uv, opaque: true }, op));
                }
            }

            // foto ou vídeo
            let media_key = visual.as_ref().filter(|_| show_media).map(|v| format!("{}|{}|{}", v.file, v.looped, play_video));
            self.f_media.set(media_key.clone(), now, dur);
            if let (Some(v), Some(key)) = (visual.as_ref().filter(|_| show_media), media_key.as_ref()) {
                let path = lumen_core::remote::path(&self.set.media_dir, &v.file);
                if v.kind == MediaKind::Video && play_video && self.mpv.is_some() {
                    if self.video.is_none() && self.may_retry() {
                        self.video =
                            Video::new(self.mpv.clone().unwrap(), self.set.audible, self.set.hw_decode, self.set.audio_device.clone());
                        self.video_failed = self.video.is_none().then(Instant::now);
                    }
                    if let Some(vid) = &mut self.video {
                        vid.open(&path, v.looped, crate::sound::start_ms(&pb, v.looped, v.duration_ms, now_ms));
                        vid.follow.fade_ms = self.set.sound_fade_ms as u64;
                        // Cena no ar com sons marcados e sem o vídeo: ele continua, mudo.
                        let marked = st.marked(&self.set.cfg.id).filter(|_| self.set.cfg.scenes);
                        let open = lumen_core::scenes::heard(marked, "video");
                        vid.follow.gain = if open { self.set.sound_volume as f32 / 100.0 } else { 0.0 };
                        vid.follow.main = self.set.audible.then_some((crate::sound::meter::VIDEO, &crate::sound::SCREEN));
                        vid.sync(&pb, v.looped, v.duration_ms, self.set.audible, now_ms);
                        vid.frame(&gpu, phys);
                        if let Some(t) = &vid.tex {
                            self.media_tex.insert(key.clone(), (t.clone(), true));
                        }
                    }
                    // Tocando, cada quadro acorda o telão (`idle`). O resto (fim do vídeo, acertar
                    // com o estado, tirar do mudo) é conferido 10 vezes por segundo.
                    self.look_video = pb.playing && self.video.is_some();
                    sooner(Wake::In(Duration::from_millis(100)), &mut wake);
                } else {
                    if let Some(vid) = &mut self.video {
                        vid.stop();
                    }
                    // Foto, ou miniatura do vídeo parado.
                    let file = if v.kind == MediaKind::Video { v.thumb.clone() } else { Some(v.file.clone()) };
                    if let Some(f) = file {
                        let p = self.set.media_dir.join(f);
                        used_images.insert(p.to_string_lossy().to_string());
                        let max = if is_loop_bg { phys_cover(phys) } else { phys };
                        if let Some(t) = self.images.get(&p, max) {
                            self.media_tex.insert(key.clone(), (t, false));
                        }
                    }
                }
            } else if let Some(vid) = &mut self.video {
                vid.stop();
            }
            for (key, op) in self.f_media.items(now) {
                draws.push(Draw::full(Fill::Solid([0, 0, 0, 255]), op));
                if let Some((t, opaque)) = self.media_tex.get(&key).cloned() {
                    let cover = key.contains("|true|") && is_loop_bg;
                    let (r, uv) = fit([0.0, 0.0, W as f32, H as f32], t.w, t.h, cover);
                    draws.push(Draw::at(r, Fill::Tex { tex: t, uv, opaque }, op));
                }
            }
            let alive: std::collections::HashSet<String> = self.f_media.keys().map(str::to_string).collect();
            self.media_tex.retain(|k, _| alive.contains(k));

            if st.live_media.as_ref().is_some_and(|m| m.kind == MediaKind::Audio) {
                self.cpu_layer(Cpu::Note, 1.0, &mut draws);
            }
        } else if let Some(vid) = &mut self.video {
            vid.stop();
        }
        let media_end = draws.len();

        // ----- logo (F3) -----
        self.f_logo.set((mode == OutputMode::Logo).then(|| "logo".to_string()), now, dur);
        for (_, op) in self.f_logo.items(now) {
            self.cpu_layer(Cpu::Logo, op, &mut draws);
        }
        let logo_end = draws.len();

        // ----- slide em imagem (apresentação) -----
        let slide_img = slide.as_ref().and_then(|s| s.image.clone()).filter(|_| mode == OutputMode::Normal && l.text);
        self.f_slideimg.set(slide_img.clone(), now, dur);
        for (file, op) in self.f_slideimg.items(now) {
            draws.push(Draw::full(Fill::Solid([0, 0, 0, 255]), op));
            let p = self.set.media_dir.join(&file);
            used_images.insert(p.to_string_lossy().to_string());
            if let Some(t) = self.images.get(&p, phys) {
                let (r, uv) = fit([0.0, 0.0, W as f32, H as f32], t.w, t.h, false);
                draws.push(Draw::at(r, Fill::Tex { tex: t, uv, opaque: false }, op));
            }
        }

        // ----- texto: véu escuro se houver algo embaixo dele -----
        // Interativo embaixo de um texto com fundo próprio fica escondido (volta quando o texto sai).
        let it_on_air = st.interactive.showing.is_some()
            && mode != OutputMode::Black
            && !(own_bg && st.above(Layer::Text, Layer::Interactive));
        let scrim = ((show_media || (camera.is_some() && mode != OutputMode::Black)) && st.above(Layer::Text, Layer::Media))
            || (it_on_air && st.above(Layer::Text, Layer::Interactive));
        let text_key = slide.as_ref().filter(|_| show_text).map(|s| self.text_key(s, scrim));
        self.f_text.set(text_key, now, dur);
        let texts = self.f_text.items(now);
        for (key, op) in texts {
            // A camada pode ser de um slide que já saiu: o conteúdo vem da chave.
            if let Some(t) = self.layers.get(&key).cloned() {
                draws.push(Draw::layer(t, op));
            } else if let Some(s) = slide.as_ref().filter(|s| self.text_key(s, scrim) == key) {
                let s = s.clone();
                self.cpu_layer(Cpu::Text { slide: &s, scrim }, op, &mut draws);
            }
        }

        let text_end = draws.len();

        // ----- relógio -----
        if l.clock && mode != OutputMode::Black {
            let t = chrono::Local::now();
            self.cpu_layer(Cpu::Clock(t.format("%H:%M").to_string()), 1.0, &mut draws);
            sooner(Wake::In(Duration::from_millis(1000)), &mut wake);
        }

        let clock_end = draws.len();

        // ----- interativos -----
        let it = st.interactive.clone();
        let it_key = it.showing.filter(|_| it_on_air).map(|s| format!("it:{s:?}"));
        self.f_it.set(it_key, now, dur);
        let items = self.f_it.items(now);
        if !items.is_empty() {
            let view = ItView::of(&it, now_ms, self.set.quiz_url.clone(), self.set.quiz_preparing);
            if view.spinning {
                sooner(Wake::In(Duration::from_millis(45)), &mut wake);
            } else if view.ticking {
                sooner(Wake::In(Duration::from_millis(250)), &mut wake);
            }
            for (_, op) in items {
                self.cpu_layer(Cpu::Interactive(Box::new(view.clone())), op, &mut draws);
            }
        }

        let it_end = draws.len();

        // Faltando camadas antigas, limpa.
        let keep: std::collections::HashSet<String> = self
            .f_text
            .keys()
            .map(str::to_string)
            .chain(self.layers.keys().filter(|k| !k.starts_with("text:")).cloned())
            .collect();
        if self.layers.len() > 24 {
            self.layers.retain(|k, _| keep.contains(k) && (k.starts_with("text:") || k.starts_with("logo:")));
        }
        if self.scene_mode {
            self.scene_photos(&st, &mut used_images);
        }
        self.images.keep(&used_images);

        let animating = [&self.f_cam, &self.f_media, &self.f_logo, &self.f_slideimg, &self.f_text, &self.f_it]
            .iter()
            .any(|f| f.animating(now));
        if animating {
            sooner(Wake::Now, &mut wake);
        }
        if self.images.waiting() || images_arrived {
            sooner(Wake::In(Duration::from_millis(30)), &mut wake);
        }
        let ends = Ends { wall: wall_end, media: media_end, logo: logo_end, text: text_end, clock: clock_end, it: it_end };
        (stacked(draws, ends, st.layers()), wake)
    }

    fn wallpaper(&mut self, bg: &Background, draws: &mut Vec<Draw>, used: &mut std::collections::HashSet<String>, wake: &mut Wake, phys: (u32, u32)) {
        let full = [0.0, 0.0, W as f32, H as f32];
        match bg {
            Background::Color { color } => draws.push(Draw::full(Fill::Solid(hex(color)), 1.0)),
            Background::Gradient { from, to } => draws.push(Draw::full(Fill::Gradient { from: hex(from), to: hex(to), deg: 135.0 }, 1.0)),
            Background::Image { file } => {
                draws.push(Draw::full(Fill::Solid([0, 0, 0, 255]), 1.0));
                let p = self.set.media_dir.join(file);
                used.insert(p.to_string_lossy().to_string());
                if let Some(t) = self.images.get(&p, phys_cover(phys)) {
                    let (r, uv) = fit(full, t.w, t.h, true);
                    draws.push(Draw::at(r, Fill::Tex { tex: t, uv, opaque: false }, 1.0));
                }
            }
            Background::Video { file, thumb } => {
                draws.push(Draw::full(Fill::Solid([0, 0, 0, 255]), 1.0));
                let path = self.set.media_dir.join(file);
                if self.set.video_backgrounds && self.mpv.is_some() {
                    if self.bg_video.is_none() && self.may_retry() {
                        self.bg_video = Video::new(self.mpv.clone().unwrap(), false, self.set.hw_decode, None);
                        self.video_failed = self.bg_video.is_none().then(Instant::now);
                    }
                    if let Some(v) = &mut self.bg_video {
                        v.open(&path.to_string_lossy(), true, 0);
                        v.player.set_paused(false);
                        v.frame(&self.comp.gpu().clone(), phys_cover(phys));
                        if let Some(t) = v.tex.clone() {
                            let (r, uv) = fit(full, t.w, t.h, true);
                            draws.push(Draw::at(r, Fill::Tex { tex: t, uv, opaque: true }, 1.0));
                        }
                    }
                    self.look_bg = self.bg_video.is_some();
                    sooner(Wake::In(Duration::from_millis(500)), wake);
                    return;
                }
                if let Some(th) = thumb {
                    let p = self.set.media_dir.join(th);
                    used.insert(p.to_string_lossy().to_string());
                    if let Some(t) = self.images.get(&p, phys_cover(phys)) {
                        let (r, uv) = fit(full, t.w, t.h, true);
                        draws.push(Draw::at(r, Fill::Tex { tex: t, uv, opaque: false }, 1.0));
                    }
                }
            }
        }
        if !matches!(bg, Background::Video { .. }) {
            if let Some(v) = &mut self.bg_video {
                v.stop();
            }
        }
    }

    fn may_retry(&self) -> bool {
        self.video_failed.is_none_or(|t| t.elapsed() > Duration::from_secs(10))
    }

    fn text_key(&self, s: &Slide, scrim: bool) -> String {
        let c = &self.set.cfg;
        format!(
            "text:{}\u{0}{}\u{0}{:?}\u{0}{scrim}\u{0}{}\u{0}{}\u{0}{}\u{0}{:?}",
            s.label,
            s.text,
            s.footer,
            self.safe_margin(),
            c.text_scale,
            self.set.text_effects,
            self.set.text
        )
    }

    /// Desenha (ou reaproveita) uma camada da CPU e põe na pilha.
    fn cpu_layer(&mut self, layer: Cpu<'_>, op: f32, draws: &mut Vec<Draw>) {
        let key = match &layer {
            Cpu::Text { slide, scrim } => self.text_key(slide, *scrim),
            Cpu::Logo => format!("logo:{}", self.set.church),
            Cpu::Clock(t) => format!("clock:{t}:{}", self.safe_margin()),
            Cpu::Note => "note".into(),
            Cpu::Interactive(v) => format!("it:{}", v.key),
            Cpu::Hint(n) => format!("hint:{n}"),
        };
        if let Some(t) = self.layers.get(&key) {
            draws.push(Draw::layer(t.clone(), op));
            return;
        }
        let mut c = Canvas::new(self.s);
        let sm = self.safe_margin();
        match layer {
            Cpu::Text { slide, scrim } => draw_text(&mut c, slide, scrim, sm, self.set.cfg.text_scale as f32, self.set.text_effects, &self.set.text),
            Cpu::Logo => draw_logo(&mut c, &self.set.church),
            Cpu::Clock(t) => draw_clock(&mut c, &t, sm),
            Cpu::Note => {
                c.text("♪", &Style::new(64.0, 400).right().color(rgba(255, 255, 255, 0.85)), 0.0, 40.0, W as f32 - 48.0);
            }
            Cpu::Interactive(v) => draw_interactive(&mut c, &v),
            Cpu::Hint(n) => draw_hint(&mut c, &n, self.set.dpi / self.s.max(0.1)),
        }
        let t = Arc::new(Tex::from_rgba(self.comp.gpu(), c.pm.width(), c.pm.height(), c.data()));
        // Camadas que mudam muito (interativos, relógio) não acumulam.
        let prefix = key.split(':').next().unwrap_or("").to_string();
        if matches!(prefix.as_str(), "it" | "clock" | "hint") {
            self.layers.retain(|k, _| !k.starts_with(&format!("{prefix}:")));
        }
        self.layers.insert(key, t.clone());
        draws.push(Draw::layer(t, op));
    }
}

/// Tamanho máximo para uma imagem que cobre a tela (pode sobrar nas bordas).
/// Onde termina cada grupo de `draws`, na ordem em que `frame` desenha.
struct Ends {
    wall: usize,
    media: usize,
    logo: usize,
    text: usize,
    clock: usize,
    it: usize,
}

/// Remonta na ordem da pilha: papel de parede e logo, depois mídia, texto e
/// interativos como `LiveState::stack` manda, e por cima relógio, aviso e dica.
fn stacked(draws: Vec<Draw>, e: Ends, order: [Layer; 3]) -> Vec<Draw> {
    let mut d = draws.into_iter();
    let mut take = |n: usize| d.by_ref().take(n).collect::<Vec<_>>();
    let wall = take(e.wall);
    let media = take(e.media - e.wall);
    let logo = take(e.logo - e.media);
    let text = take(e.text - e.logo);
    let clock = take(e.clock - e.text);
    let it = take(e.it - e.clock);
    let rest = take(usize::MAX);
    let mut out = wall;
    out.extend(logo);
    let (mut media, mut text, mut it) = (Some(media), Some(text), Some(it));
    for l in order {
        let g = match l {
            Layer::Media => media.take(),
            Layer::Text => text.take(),
            Layer::Interactive => it.take(),
        };
        out.extend(g.unwrap_or_default());
    }
    out.extend(clock);
    out.extend(rest);
    out
}

fn phys_cover(p: (u32, u32)) -> (u32, u32) {
    (p.0 * 2, p.1 * 2)
}

// ---------- Desenho das camadas ----------

/// Texto do slide, igual ao `.content` do SlideView: caixa com margens,
/// tamanho automático (112 px até caber), rodapé (referência) embaixo.
/// Fundo próprio do texto no ar: versículo, o da Bíblia (Configurações › Bíblia); música e texto,
/// o das letras (Configurações › Texto e slides). Imagem ou preto liso.
fn text_background(ts: &TextStyle, verse: bool) -> Background {
    match if verse { &ts.bible_background } else { &ts.text_background } {
        Some(file) => Background::Image { file: file.clone() },
        None => Background::Color { color: "#000000".into() },
    }
}

/// Mesmas medidas do `SlideView.svelte` (o telão web).
#[allow(clippy::too_many_arguments)]
fn draw_text(c: &mut Canvas, slide: &Slide, scrim: bool, sm: f32, scale: f32, effects: bool, ts: &TextStyle) {
    if scrim && !ts.contrast {
        c.rect(0.0, 0.0, W as f32, H as f32, rgba(0, 0, 0, 0.38));
    }
    let align = match ts.align {
        TextAlign::Left => Align::Left,
        TextAlign::Center => Align::Center,
        TextAlign::Right => Align::Right,
    };
    let family = Some(ts.font.trim()).filter(|f| !f.is_empty());
    let (px, py) = (160.0 + sm * 19.2, 96.0 + sm * 10.8);
    let (bw, bh) = (W as f32 - px * 2.0, H as f32 - py * 2.0);
    let foot_style = Style::new(34.0, 600).align(align).spacing(0.14).color(rgba(255, 255, 255, 0.75)).family(family);
    let mut foot = slide.visible_footer(ts).map(|f| c.layout(f, &foot_style, Some(bw)));
    let foot_h = foot.as_ref().map(|f| f.height + 40.0).unwrap_or(0.0);
    let limit = 760f32.min(bh - foot_h);
    let max = (ts.size.max_px() * scale / 100.0).round();
    let min = 36f32.min(max);
    let shadow = (effects && ts.shadow).then_some(Shadow { dy: 4.0, blur: 18.0, alpha: 0.55 });
    let mut size = max;
    let mut laid;
    loop {
        let st = Style::new(size, ts.weight.css()).align(align).line(1.18).balance().shadow(shadow).family(family);
        laid = c.layout(&slide.text, &st, Some(bw));
        if (laid.height <= limit + 1.0 && !laid.overflow) || size <= min {
            break;
        }
        size -= 4.0;
    }
    let total = laid.height.min(760.0) + foot_h;
    let y = match ts.position {
        TextPosition::Top => py,
        TextPosition::Middle => py + (bh - total) / 2.0,
        TextPosition::Bottom => py + bh - total,
    };
    // Alto contraste: faixa escura atrás do texto, de ponta a ponta.
    if ts.contrast && !slide.text.trim().is_empty() {
        c.rect(0.0, y - 40.0, W as f32, total + 80.0, rgba(0, 0, 0, 0.82));
    }
    c.draw(&mut laid, px, y, bw, 1.0);
    if let Some(f) = &mut foot {
        c.draw(f, px, y + laid.height.min(760.0) + 40.0, bw, 1.0);
    }
}

/// Tela de logo: o nome da igreja, grande, no meio da tela preta (igual ao `.logo` do `SlideView`).
fn draw_logo(c: &mut Canvas, church: &str) {
    c.rect(0.0, 0.0, W as f32, H as f32, [0, 0, 0, 255]);
    let name = if church.trim().is_empty() { "Lumen" } else { church };
    let st = Style::new(96.0, 800).center();
    let mut laid = c.layout(name, &st, Some(W as f32 - 240.0));
    let y = (H as f32 - laid.height) / 2.0;
    c.draw(&mut laid, 120.0, y, W as f32 - 240.0, 1.0);
}

fn draw_clock(c: &mut Canvas, t: &str, sm: f32) {
    let st = Style::new(52.0, 800).right().shadow(Some(Shadow { dy: 2.0, blur: 12.0, alpha: 0.6 }));
    let right = 48.0 + sm * 19.2;
    c.text(t, &st, 0.0, 32.0 + sm * 10.8, W as f32 - right);
}

fn draw_hint(c: &mut Canvas, name: &str, k: f32) {
    let st = Style::new(13.0 * k, 600);
    let label = format!("Fechar {name}   Esc");
    let w = c.width_of(&label, &st);
    let (pw, ph) = (w + 28.0 * k, 32.0 * k);
    let x = (W as f32 - pw) / 2.0;
    c.rrect(x, 16.0 * k, pw, ph, ph / 2.0, rgba(20, 22, 30, 0.85));
    let mut l = c.layout(&label, &st, None);
    let lh = l.height;
    c.draw(&mut l, x + 14.0 * k, 16.0 * k + (ph - lh) / 2.0, w, 1.0);
}

// ---------- Interativos ----------

/// O que a tela do interativo mostra agora (a chave muda quando o desenho muda).
#[derive(Debug, Clone)]
pub struct ItView {
    key: String,
    kind: Option<Showing>,
    /// Contagem: título, relógio, subtítulo.
    cd: Option<(String, String, String)>,
    quiz: Option<QuizView>,
    raffle: Option<(bool, String, String)>,
    spinning: bool,
    ticking: bool,
}

#[derive(Debug, Clone)]
struct QuizView {
    title: String,
    ranking: Option<Vec<(String, u32)>>,
    index: usize,
    left: u64,
    reveal: bool,
    text: String,
    options: Vec<String>,
    correct: usize,
    pct: Vec<u32>,
    total: usize,
    url: Option<String>,
    /// Link público sendo criado (sem `url`).
    preparing: bool,
    /// Sala de espera (antes da primeira pergunta).
    lobby: Option<LobbyView>,
    /// (Já responderam, conectados): "Faltam 5 de 23".
    room: (usize, usize),
    /// Contagem do automático: "Resposta em 3", "Próxima pergunta em 8".
    step: Option<String>,
}

#[derive(Debug, Clone)]
struct LobbyView {
    names: Vec<String>,
    /// Quantos não couberam ("+5").
    extra: usize,
    /// Últimos que entraram (`true`) e saíram, o mais novo primeiro.
    feed: Vec<(String, bool)>,
}

/// Nomes na sala de espera (igual a `lobbyNames` do interactive.ts).
const LOBBY_MAX: usize = 12;

/// Quem entrou por último primeiro, depois os outros em ordem alfabética; no máximo `LOBBY_MAX`.
fn lobby_names(q: &Quiz) -> (Vec<String>, usize) {
    let mut left: Vec<String> = q.online.values().cloned().collect();
    let mut out = Vec::new();
    for p in q.feed.iter().rev().filter(|p| p.joined) {
        if let Some(i) = left.iter().position(|n| *n == p.name) {
            out.push(left.remove(i));
        }
    }
    left.sort_by_key(|n| n.to_lowercase());
    out.extend(left);
    let extra = out.len().saturating_sub(LOBBY_MAX);
    out.truncate(LOBBY_MAX);
    (out, extra)
}

pub fn fmt_clock(ms: i64) -> String {
    let s = (ms.max(0) as f64 / 1000.0).ceil() as i64;
    let (h, m, x) = (s / 3600, (s % 3600) / 60, s % 60);
    if h > 0 { format!("{h}:{m:02}:{x:02}") } else { format!("{m:02}:{x:02}") }
}

fn fmt_pts(n: u32) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, ch) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push('.');
        }
        out.push(ch);
    }
    out
}

impl ItView {
    fn of(it: &Interactive, now: u64, url: Option<String>, preparing: bool) -> Self {
        let mut v = ItView { key: String::new(), kind: it.showing, cd: None, quiz: None, raffle: None, spinning: false, ticking: false };
        match it.showing {
            Some(Showing::Countdown) => {
                if let Some(c) = &it.countdown {
                    let title = if c.title.is_empty() { "O culto começa em".to_string() } else { c.title.clone() };
                    v.cd = Some((title, fmt_clock(c.left_ms(now) as i64), c.subtitle.clone()));
                    // Pausada, o número não muda: não precisa redesenhar a cada segundo.
                    v.ticking = c.paused_left_ms.is_none();
                }
            }
            Some(Showing::Quiz) => {
                if let Some(q) = &it.quiz {
                    let question = q.def.questions.get(q.index);
                    let counts = q.counts();
                    let total: usize = counts.iter().map(|c| *c as usize).sum();
                    let left = (q.started_ms + q.def.seconds as u64 * 1000).saturating_sub(now).div_ceil(1000);
                    v.ticking = (!q.reveal && !q.ranking && !q.lobby) || q.step.is_some();
                    let step = q.step.map(|s| {
                        let n = s.at_ms.saturating_sub(now).div_ceil(1000);
                        match s.what {
                            StepKind::Reveal => format!("Resposta em {n}"),
                            StepKind::Next if q.index + 1 >= q.def.questions.len() => format!("Ranking final em {n}"),
                            StepKind::Next => format!("Próxima pergunta em {n}"),
                        }
                    });
                    let lobby = q.lobby.then(|| {
                        let (names, extra) = lobby_names(q);
                        let feed = q.feed.iter().rev().take(3).map(|p| (p.name.clone(), p.joined)).collect();
                        LobbyView { names, extra, feed }
                    });
                    v.quiz = Some(QuizView {
                        title: q.def.title.clone(),
                        ranking: q.ranking.then(|| q.ranking().into_iter().take(8).collect()),
                        index: q.index,
                        left,
                        reveal: q.reveal,
                        text: question.map(|x| x.text.clone()).unwrap_or_default(),
                        options: question.map(|x| x.options.clone()).unwrap_or_default(),
                        correct: question.map(|x| x.correct as usize).unwrap_or(0),
                        pct: counts.iter().map(|c| if total > 0 { (100.0 * *c as f64 / total as f64).round() as u32 } else { 0 }).collect(),
                        total,
                        url: url.clone(),
                        preparing: preparing && url.is_none(),
                        lobby,
                        room: q.answered(),
                        step,
                    });
                }
            }
            Some(Showing::Raffle) => {
                if let Some(r) = &it.raffle {
                    let spinning = now.saturating_sub(r.at_ms) < 2500;
                    let names: Vec<&String> = r.pool.iter().chain(r.picked.iter()).collect();
                    let name = if spinning {
                        names.get(((now / 90) as usize) % names.len().max(1)).map(|s| s.to_string()).unwrap_or_default()
                    } else {
                        r.picked.last().cloned().unwrap_or_default()
                    };
                    let before = if !spinning && r.picked.len() > 1 {
                        let prev = &r.picked[..r.picked.len() - 1];
                        prev[prev.len().saturating_sub(4)..].join(" · ")
                    } else {
                        String::new()
                    };
                    v.spinning = spinning;
                    v.raffle = Some((spinning, name, before));
                }
            }
            None => {}
        }
        let quiz_key = v.quiz.as_ref().map(|q| (q.index, q.left, q.reveal, &q.pct, q.total, &q.ranking, &q.text, q.room, &q.step, q.lobby.as_ref().map(|l| (&l.names, l.extra, &l.feed)), &q.url, q.preparing));
        v.key = format!("{:?}|{:?}|{:?}|{:?}", v.kind, v.cd, quiz_key, v.raffle);
        v
    }
}

fn draw_interactive(c: &mut Canvas, v: &ItView) {
    let (w, h) = (W as f32, H as f32);
    c.radial(0.3 * w, 0.1 * h, 1.2 * w, h, &[(0.0, hex("#2a2366")), (0.6, hex("#12132a")), (1.0, hex("#0b0c16"))]);
    let kicker = |color: [u8; 4]| Style::new(34.0, 800).center().spacing(0.24).color(color);
    let gold = hex("#ffb547");
    let dim = rgba(255, 255, 255, 0.75);
    match v.kind {
        Some(Showing::Countdown) => {
            let Some((title, clock, sub)) = &v.cd else { return };
            c.linear(0.0, 0.0, w, h, 0.0, 170.0, &[(0.0, hex("#1b3a4a")), (1.0, hex("#0e1a28"))]);
            let mut k = c.layout(&title.to_uppercase(), &kicker(rgba(255, 255, 255, 0.85)), Some(w - 160.0));
            let mut big = c.layout(clock, &Style::new(330.0, 900).center().line(1.0).spacing(-0.02), None);
            let mut s = (!sub.is_empty()).then(|| c.layout(sub, &Style::new(40.0, 400).center().color(dim), Some(w - 160.0)));
            let total = k.height + 12.0 + big.height + s.as_ref().map(|s| 12.0 + s.height).unwrap_or(0.0);
            let mut y = (h - total) / 2.0;
            c.draw(&mut k, 80.0, y, w - 160.0, 1.0);
            y += k.height + 12.0;
            let bw = big.width;
            c.draw(&mut big, (w - bw) / 2.0, y, bw, 1.0);
            y += big.height + 12.0;
            if let Some(s) = &mut s {
                c.draw(s, 80.0, y, w - 160.0, 1.0);
            }
        }
        Some(Showing::Quiz) => {
            let Some(q) = &v.quiz else { return };
            if let Some(lb) = &q.lobby {
                draw_lobby(c, q, lb);
                return;
            }
            if let Some(rank) = &q.ranking {
                let (x, bw) = (360.0, 1200.0);
                let mut y = 110.0;
                y += c.text(&format!("Ranking · {}", q.title).to_uppercase(), &kicker(gold), x, y, bw) + 20.0 + 18.0;
                if rank.is_empty() {
                    c.text("Ninguém pontuou ainda.", &Style::new(40.0, 400).center().color(dim), x, y, bw);
                }
                for (i, (name, pts)) in rank.iter().enumerate() {
                    let rh = 50.0 * 1.2 + 36.0;
                    let bg = if i == 0 { rgba(255, 181, 71, 0.22) } else { rgba(255, 255, 255, 0.08) };
                    c.rrect(x, y, bw, rh, 18.0, bg);
                    let row = Style::new(50.0, 700);
                    let ty = y + 18.0;
                    c.text(&(i + 1).to_string(), &row.clone().color(gold), x + 34.0, ty, 60.0);
                    c.text(&format!("{} pts", fmt_pts(*pts)), &row.clone().right().color(rgba(255, 255, 255, 0.8)), x + 34.0, ty, bw - 68.0);
                    c.text(name, &row, x + 34.0 + 90.0, ty, bw - 68.0 - 90.0 - 300.0);
                    y += rh + 18.0;
                }
                return;
            }
            let (x, bw) = (140.0, 1640.0);
            let mut y = 90.0;
            y += c.text(&format!("Pergunta {}", q.index + 1).to_uppercase(), &kicker(gold), x, y, bw);
            if !q.reveal && q.step.is_none() {
                c.circle(x + bw - 55.0, 90.0 - 20.0 + 55.0, 55.0, rgba(255, 255, 255, 0.12));
                let st = Style::new(52.0, 900).center();
                let l = c.layout(&q.left.to_string(), &st, Some(110.0));
                let mut l = l;
                let lh = l.height;
                c.draw(&mut l, x + bw - 110.0, 90.0 - 20.0 + (110.0 - lh) / 2.0, 110.0, 1.0);
            }
            y += 26.0;
            let qx = x + (bw - 1500.0) / 2.0;
            y += c.text(&q.text, &Style::new(84.0, 800).center().line(1.12), qx, y, 1500.0) + 60.0;
            let colors = ["#e5484d", "#3e63dd", "#f5a524", "#30a46c"];
            let ow = (bw - 28.0) / 2.0;
            for (i, o) in q.options.iter().enumerate() {
                let (col, row) = ((i % 2) as f32, (i / 2) as f32);
                let (mut ox, mut oy, mut owi, mut oh) = (x + col * (ow + 28.0), y + row * (150.0 + 28.0), ow, 150.0);
                let right = q.reveal && i == q.correct;
                let faded = q.reveal && i != q.correct;
                if right {
                    // Maior e com contorno branco.
                    let (dw, dh) = (owi * 0.04, oh * 0.04);
                    ox -= dw / 2.0;
                    oy -= dh / 2.0;
                    owi += dw;
                    oh += dh;
                    c.rrect_ring(ox, oy, owi, oh, 22.0, 8.0, [255, 255, 255, 255]);
                }
                let mut color = hex(colors[i % 4]);
                if faded {
                    color[3] = (255.0 * 0.28) as u8;
                }
                c.rrect(ox, oy, owi, oh, 22.0, color);
                let a = if faded { 0.28 } else { 1.0 };
                let st = Style::new(54.0, 800).color(rgba(255, 255, 255, a));
                let letter = ["A", "B", "C", "D"][i % 4];
                let mut lt = c.layout(letter, &st.clone().color(rgba(255, 255, 255, 0.85 * a)), None);
                let lw = lt.width;
                let ty = oy + (oh - lt.height) / 2.0;
                c.draw(&mut lt, ox + 40.0, ty, lw, 1.0);
                let pct_w = if q.reveal { 170.0 } else { 0.0 };
                let tx = ox + 40.0 + lw + 14.0;
                let mut lo = c.layout(o, &st, Some(owi - (tx - ox) - 40.0 - pct_w));
                let lh = lo.height;
                c.draw(&mut lo, tx, oy + (oh - lh) / 2.0, owi - (tx - ox) - 40.0 - pct_w, 1.0);
                if q.reveal {
                    let p = q.pct.get(i).copied().unwrap_or(0);
                    c.text(&format!("{p}%"), &st.clone().right(), ox, ty, owi - 40.0);
                }
            }
            if (q.url.is_some() || q.room.1 > 0) && !q.reveal {
                let by = 90.0 + 900.0 + 40.0 - 170.0;
                let mut tx = x;
                if let Some(url) = &q.url {
                    c.rrect(x, by, 170.0, 170.0, 16.0, [255, 255, 255, 255]);
                    c.qr(url, x + 6.0, by + 6.0, 158.0);
                    tx = x + 170.0 + 22.0;
                }
                let mut a = c.layout("Vote pelo celular", &Style::new(36.0, 700), None);
                let (done, online) = q.room;
                let line = if online == 0 {
                    format!("{} {}", q.total, if q.total == 1 { "resposta" } else { "respostas" })
                } else if done >= online {
                    "Todos responderam!".to_string()
                } else {
                    format!("Faltam {} de {online}", online - done)
                };
                let mut b = c.layout(&line, &Style::new(28.0, 500).color(rgba(255, 255, 255, 0.7)), None);
                let th = a.height + b.height;
                let ty = by + (170.0 - th) / 2.0;
                let (aw, bw2, ah) = (a.width, b.width, a.height);
                c.draw(&mut a, tx, ty, aw, 1.0);
                c.draw(&mut b, tx, ty + ah, bw2, 1.0);
            }
            // Contagem do automático, no canto de baixo à direita.
            if let Some(label) = &q.step {
                let mut t = c.layout(label, &Style::new(44.0, 800).color(hex("#1a1405")), None);
                let (tw, th) = (t.width, t.height);
                let pw = tw + 88.0;
                let (px, py) = (x + bw - pw, 90.0 + 900.0 + 40.0 - 96.0);
                c.rrect(px, py, pw, 96.0, 48.0, gold);
                c.draw(&mut t, px + 44.0, py + (96.0 - th) / 2.0, tw, 1.0);
            }
        }
        Some(Showing::Raffle) => {
            let Some((spinning, name, before)) = &v.raffle else { return };
            let mut k = c.layout(if *spinning { "SORTEANDO…" } else { "SORTEADO" }, &kicker(gold), Some(w - 160.0));
            let color = if *spinning { rgba(255, 255, 255, 0.7) } else { [255, 255, 255, 255] };
            let mut n = c.layout(name, &Style::new(170.0, 900).center().line(1.05).color(color), Some(w - 160.0));
            let mut b = (!before.is_empty()).then(|| c.layout(&format!("Antes: {before}"), &Style::new(40.0, 400).center().color(dim), Some(w - 160.0)));
            let total = k.height + 30.0 + n.height + b.as_ref().map(|b| 30.0 + b.height).unwrap_or(0.0);
            let mut y = (h - total) / 2.0;
            c.draw(&mut k, 80.0, y, w - 160.0, 1.0);
            y += k.height + 30.0;
            c.draw(&mut n, 80.0, y, w - 160.0, 1.0);
            y += n.height + 30.0;
            if let Some(b) = &mut b {
                c.draw(b, 80.0, y, w - 160.0, 1.0);
            }
        }
        None => {}
    }
}

/// Sala de espera do quiz (as medidas são as do `InteractiveScreen.svelte`).
fn draw_lobby(c: &mut Canvas, q: &QuizView, lb: &LobbyView) {
    let gold = hex("#ffb547");
    let dim = rgba(255, 255, 255, 0.75);
    let kicker = Style::new(34.0, 800).spacing(0.24).color(gold);
    // Esquerda: o QR e o endereço.
    let (lx, lw) = (140.0, 560.0);
    c.text("ENTRE PELO CELULAR", &kicker.clone().center(), lx, 130.0, lw);
    let (qx, qy, qs) = (180.0, 210.0, 480.0);
    match &q.url {
        Some(url) => {
            c.rrect(qx, qy, qs, qs, 24.0, [255, 255, 255, 255]);
            c.qr(url, qx + 14.0, qy + 14.0, qs - 28.0);
            c.text(url, &Style::new(30.0, 600).center().color(rgba(255, 255, 255, 0.8)), lx, qy + qs + 30.0, lw);
        }
        None => {
            c.rrect(qx, qy, qs, qs, 24.0, rgba(255, 255, 255, 0.08));
            let msg = if q.preparing { "Preparando o link…" } else { "Ligue o controle pelo celular em Configurações" };
            let mut t = c.layout(msg, &Style::new(34.0, 600).center().color(rgba(255, 255, 255, 0.6)), Some(qs - 100.0));
            let th = t.height;
            c.draw(&mut t, qx + 50.0, qy + (qs - th) / 2.0, qs - 100.0, 1.0);
        }
    }
    // Direita: título, quantos estão conectados, os nomes e quem entrou e saiu.
    let (rx, rw) = (800.0, 980.0);
    c.text("O QUIZ VAI COMEÇAR", &kicker, rx, 130.0, rw);
    c.text(&q.title, &Style::new(72.0, 800).line(1.1), rx, 185.0, rw);
    let count = q.room.1;
    let mut n = c.layout(&count.to_string(), &Style::new(180.0, 900).line(1.0), None);
    let (nw, nh) = (n.width, n.height);
    c.draw(&mut n, rx, 370.0, nw, 1.0);
    let mut l = c.layout(if count == 1 { "conectado" } else { "conectados" }, &Style::new(48.0, 700).color(dim), None);
    let (lw2, lh) = (l.width, l.height);
    c.draw(&mut l, rx + nw + 28.0, 370.0 + nh - lh - 20.0, lw2, 1.0);
    let top = 590.0;
    let chip = Style::new(36.0, 700);
    let ch = 36.0 * 1.2 + 24.0;
    let mut items: Vec<(String, bool)> = lb.names.iter().map(|n| (n.clone(), false)).collect();
    if lb.extra > 0 {
        items.push((format!("+{}", lb.extra), true));
    }
    if items.is_empty() {
        c.text("Ninguém entrou ainda.", &Style::new(40.0, 400).color(dim), rx, top, rw);
    }
    let (mut cx, mut cy) = (rx, top);
    for (name, more) in &items {
        let mut t = c.layout(name, &chip, None);
        let tw = t.width.min(rw - 52.0);
        let cw = tw + 52.0;
        if cx > rx && cx + cw > rx + rw {
            cx = rx;
            cy += ch + 16.0;
        }
        if cy + ch > top + 316.0 {
            break;
        }
        c.rrect(cx, cy, cw, ch, ch / 2.0, if *more { rgba(255, 181, 71, 0.22) } else { rgba(255, 255, 255, 0.1) });
        c.draw(&mut t, cx + 26.0, cy + 12.0, tw, 1.0);
        cx += cw + 16.0;
    }
    let mut fx = rx;
    for (name, joined) in &lb.feed {
        let txt = format!("{name} {}", if *joined { "entrou" } else { "saiu" });
        let mut t = c.layout(&txt, &Style::new(32.0, 600).color(rgba(255, 255, 255, 0.85)), None);
        let (tw, th) = (t.width, t.height);
        if fx + 30.0 + tw > rx + rw {
            break;
        }
        c.circle(fx + 8.0, 950.0 + th / 2.0, 8.0, if *joined { hex("#30a46c") } else { hex("#e5484d") });
        c.draw(&mut t, fx + 30.0, 950.0, tw, 1.0);
        fx += 30.0 + tw + 40.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lobby_puts_the_newest_first() {
        use lumen_core::interactive::{Presence, QuizDef};
        let mut q = Quiz {
            def: QuizDef { title: "T".into(), questions: vec![], seconds: 20, auto: false, reveal_after: 3, next_after: 8 },
            index: 0,
            started_ms: 0,
            reveal: false,
            ranking: false,
            votes: Default::default(),
            names: Default::default(),
            scores: Default::default(),
            lobby: true,
            online: [("1", "caio"), ("2", "Ana"), ("3", "Bia")].iter().map(|(a, b)| (a.to_string(), b.to_string())).collect(),
            feed: vec![],
            step: None,
        };
        q.feed.push(Presence { name: "Bia".into(), joined: true, at_ms: 1 });
        q.feed.push(Presence { name: "Dan".into(), joined: true, at_ms: 2 });
        q.feed.push(Presence { name: "Dan".into(), joined: false, at_ms: 3 });
        assert_eq!(lobby_names(&q), (vec!["Bia".to_string(), "Ana".into(), "caio".into()], 0));
        for i in 0..20 {
            q.online.insert(format!("x{i}"), format!("P{i:02}"));
        }
        let (names, extra) = lobby_names(&q);
        assert_eq!((names.len(), extra), (LOBBY_MAX, 23 - LOBBY_MAX));
    }

    #[test]
    fn fade_crossfades_old_and_new() {
        let mut f = Fader::default();
        let t0 = Instant::now();
        let d = Duration::from_millis(400);
        f.set(Some("a".into()), t0, d);
        f.set(Some("b".into()), t0 + Duration::from_millis(400), d);
        let mid = f.items(t0 + Duration::from_millis(600));
        assert_eq!(mid.len(), 2);
        let (a, b) = (mid[0].1, mid[1].1);
        assert!((a - 0.5).abs() < 0.01 && (b - 0.5).abs() < 0.01, "{mid:?}");
        assert!(f.animating(t0 + Duration::from_millis(600)));
        // Depois do fade, só a nova.
        let end = f.items(t0 + Duration::from_millis(900));
        assert_eq!(end, vec![("b".to_string(), 1.0)]);
        assert!(!f.animating(t0 + Duration::from_millis(900)));
    }

    #[test]
    fn cut_replaces_at_once() {
        let mut f = Fader::default();
        let t0 = Instant::now();
        f.set(Some("a".into()), t0, Duration::ZERO);
        f.set(Some("b".into()), t0, Duration::ZERO);
        assert_eq!(f.items(t0), vec![("b".to_string(), 1.0)]);
        f.set(None, t0, Duration::ZERO);
        assert!(f.items(t0).is_empty());
    }

    #[test]
    fn same_key_does_not_restart() {
        let mut f = Fader::default();
        let t0 = Instant::now();
        let d = Duration::from_millis(400);
        f.set(Some("a".into()), t0, d);
        f.set(Some("a".into()), t0 + Duration::from_millis(200), d);
        assert_eq!(f.items(t0 + Duration::from_millis(400)), vec![("a".to_string(), 1.0)]);
    }

    #[test]
    fn clock_format() {
        assert_eq!(fmt_clock(0), "00:00");
        assert_eq!(fmt_clock(59_001), "01:00");
        assert_eq!(fmt_clock(3_600_000 + 61_000), "1:01:01");
        assert_eq!(fmt_pts(1234567), "1.234.567");
    }
}
