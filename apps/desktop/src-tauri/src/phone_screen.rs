//! O celular no modo tela recebe o telão em vídeo: o Lumen desenha a tela dele à parte (igual ao telão,
//! com cenas, vídeos e câmeras, mesmo sem monitor ligado), o ffmpeg comprime em H.264 e o servidor
//! leva (`lumen-server/src/screen.rs`). Antes o celular abria a página web, como as TVs.
//!
//! Só se desenha quando algo muda e quando o celular já mostrou os quadros anteriores: a rede lenta
//! perde quadros, não acumula atraso. Uma linha por celular, com placa própria: o telão não espera.

use std::io::{Read, Write};
use std::process::{Child, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::mpsc::{self, sync_channel, SyncSender, TrySendError};
use std::sync::{Arc, Mutex, OnceLock, Weak};
use std::time::{Duration, Instant};

use lumen_core::stage::{OutputConfig, OutputRole, ScreenQuality};
use lumen_core::LiveState;
use lumen_render::mirror::Mirror;
use lumen_render::{wgpu, Gpu, Output, Settings, Wake};
use lumen_server::{Bytes, Flow, ScreenFn, ScreenFrame, ScreenVideo};
use tauri::{AppHandle, Manager};
use tokio::sync::mpsc as channel;

use crate::AppState;

/// Cada celular custa um desenho e uma compressão a mais.
const MAX_PHONES: usize = 2;
const FPS: u8 = 30;
/// Quadros mandados e ainda não mostrados que se aceita antes de pular: no cabo e no Wi-Fi.
const AHEAD: (u32, u32) = (5, 8);
/// A imagem parou: os últimos quadros vão de novo, e o compressor termina de acertar os detalhes.
const SETTLE: (u8, Duration) = (6, Duration::from_millis(80));

// ---------- Qualidade ----------

/// Altura da imagem e bits por segundo.
type Level = (u32, u32);
const LADDER: [Level; 4] = [(720, 1_000_000), (720, 2_000_000), (720, 4_000_000), (1080, 6_000_000)];
const CABLE: Level = (1080, 12_000_000);

/// Escolhe o tamanho e a taxa. Em Auto, desce quando a rede não leva os quadros e tenta subir depois de
/// um tempo bom (como a câmera do celular, `AutoRate.kt`).
struct Rate {
    quality: ScreenQuality,
    cable: bool,
    /// Sem placa que comprima, 1080p pesa demais no processador.
    chip: bool,
    level: usize,
    bad: u8,
    good: u32,
    /// Segundos bons antes de subir; dobra quando subir não deu certo.
    patience: u32,
    since_up: Option<u32>,
}

impl Rate {
    fn new(quality: ScreenQuality, cable: bool, chip: bool) -> Self {
        Self { quality, cable, chip, level: 2, bad: 0, good: 0, patience: 8, since_up: None }
    }

    fn now(&self) -> Level {
        let (h, rate) = match self.quality {
            ScreenQuality::P720 => LADDER[2],
            ScreenQuality::P1080 => LADDER[3],
            ScreenQuality::Auto if self.cable => CABLE,
            ScreenQuality::Auto => LADDER[self.level],
        };
        if h > 720 && !self.chip { LADDER[2] } else { (h, rate) }
    }

    /// Uma vez por segundo: quadros mandados e pulados porque o celular não tinha mostrado os anteriores.
    fn second(&mut self, sent: u32, skipped: u32, lossy: bool) {
        if self.cable || self.quality != ScreenQuality::Auto {
            return;
        }
        if let Some(s) = &mut self.since_up {
            *s += 1;
        }
        if lossy || (skipped > 0 && skipped * 5 >= sent + skipped) {
            self.good = 0;
            self.bad += 1;
            if self.bad >= 2 {
                self.bad = 0;
                if self.since_up.take().is_some_and(|s| s <= 10) {
                    self.patience = (self.patience * 2).min(120);
                }
                self.level = self.level.saturating_sub(1);
            }
        } else if sent > 0 {
            // Tela parada não diz nada da rede: só conta o segundo em que algo foi.
            self.bad = 0;
            self.good = if skipped == 0 { self.good + 1 } else { 0 };
            let top = if self.chip { LADDER.len() } else { LADDER.len() - 1 };
            if self.good >= self.patience && self.level + 1 < top {
                (self.good, self.since_up) = (0, Some(0));
                self.level += 1;
            }
        }
    }
}

// ---------- Compressor ----------

/// A placa NVIDIA comprime? Perguntado uma vez.
fn chip() -> &'static AtomicBool {
    static YES: OnceLock<AtomicBool> = OnceLock::new();
    YES.get_or_init(|| {
        let yes = lumen_core::tools::command("ffmpeg")
            .args(["-hide_banner", "-loglevel", "error", "-f", "lavfi", "-i", "color=s=640x360:d=0.1,format=rgb0", "-c:v", "h264_nvenc", "-f", "null", "-"])
            .stdin(Stdio::null())
            .output()
            .is_ok_and(|o| o.status.success());
        tracing::debug!(target: "lumen::telao", "placa NVIDIA para a tela do celular: {}", if yes { "sim" } else { "não" });
        AtomicBool::new(yes)
    })
}

/// Um ffmpeg aberto: entra a imagem, saem os quadros numerados em `out`.
struct Encoder {
    child: Child,
    tx: Option<SyncSender<Arc<Vec<u8>>>>,
    reader: Option<std::thread::JoinHandle<()>>,
    /// Já soltou algum quadro / terminou sozinho.
    worked: Arc<AtomicBool>,
    ended: Arc<AtomicBool>,
}

impl Encoder {
    fn open((h, rate): Level, chip: bool, out: channel::Sender<ScreenFrame>, flow: Arc<Flow>) -> std::io::Result<Self> {
        let w = h * 16 / 9;
        let mut cmd = lumen_core::tools::command("ffmpeg");
        cmd.args(["-hide_banner", "-loglevel", "error", "-probesize", "32", "-analyzeduration", "0", "-f", "rawvideo"])
            .args(["-pix_fmt", if chip { "rgb0" } else { "rgba" }, "-s", &format!("{w}x{h}"), "-r", &FPS.to_string(), "-i", "pipe:0"]);
        if chip {
            // A própria placa converte as cores.
            cmd.args(["-c:v", "h264_nvenc", "-preset", "p1", "-tune", "ull", "-zerolatency", "1", "-delay", "0", "-rc", "cbr"]);
        } else {
            cmd.args(["-vf", "scale=out_color_matrix=bt709:out_range=tv,format=yuv420p", "-colorspace", "bt709", "-color_primaries", "bt709"])
                .args(["-color_trc", "bt709", "-c:v", "libx264", "-preset", "ultrafast", "-tune", "zerolatency", "-threads", "2"])
                .args(["-maxrate", &rate.to_string()]);
        }
        // No Wi-Fi, quadro inteiro pequeno: um grande vai de uma vez e, com a rede fraca, não chega inteiro.
        let burst = rate / if flow.cable() { 5 } else { 12 };
        // Quadro inteiro só quando o celular pede (um compressor novo): parado, quase não usa a rede.
        cmd.args(["-profile:v", "main", "-bf", "0", "-g", "9000", "-b:v", &rate.to_string(), "-bufsize", &burst.to_string()])
            .args(["-fps_mode", "passthrough", "-flush_packets", "1", "-flvflags", "no_duration_filesize", "-f", "flv", "pipe:1"]);
        let mut child = cmd.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn()?;
        let missing = || std::io::Error::other("sem canal");
        let (mut input, output) = (child.stdin.take().ok_or_else(missing)?, child.stdout.take().ok_or_else(missing)?);
        let (tx, rx) = sync_channel::<Arc<Vec<u8>>>(1);
        std::thread::Builder::new()
            .name("tela-entrada".into())
            .spawn(move || rx.into_iter().take_while(|p| input.write_all(p).is_ok()).for_each(drop))?;
        let (worked, ended) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicBool::new(false)));
        let reader = std::thread::Builder::new().name("tela-saida".into()).spawn({
            let (worked, ended) = (worked.clone(), ended.clone());
            move || {
                let mut flv = Flv::new(std::io::BufReader::with_capacity(1 << 16, output));
                while let Ok((key, data)) = flv.next() {
                    worked.store(true, Relaxed);
                    let frame = ScreenFrame { seq: flow.next(), width: w as u16, height: h as u16, key, data };
                    match out.try_send(frame) {
                        Ok(()) => {}
                        // O quadro se perdeu: os seguintes dependem dele.
                        Err(channel::error::TrySendError::Full(_)) => flow.restart(),
                        Err(channel::error::TrySendError::Closed(_)) => break,
                    }
                }
                ended.store(true, Relaxed);
            }
        })?;
        Ok(Self { child, tx: Some(tx), reader: Some(reader), worked, ended })
    }

    /// `false`: ainda está com o anterior.
    fn push(&self, pic: &Arc<Vec<u8>>) -> bool {
        self.tx.as_ref().is_some_and(|tx| !matches!(tx.try_send(pic.clone()), Err(TrySendError::Full(_))))
    }
}

impl Drop for Encoder {
    fn drop(&mut self) {
        self.tx = None;
        let _ = self.child.kill();
        let _ = self.child.wait();
        // Nenhum quadro dele sai depois dos do próximo.
        if let Some(r) = self.reader.take() {
            let _ = r.join();
        }
    }
}

/// Lê o FLV do ffmpeg: nele cada quadro vem com o tamanho, então sai na hora (o H.264 puro só diz que um
/// quadro acabou quando o seguinte começa).
struct Flv<R> {
    from: R,
    started: bool,
    /// SPS e PPS, para ir antes de cada quadro inteiro.
    head: Vec<u8>,
}

impl<R: Read> Flv<R> {
    fn new(from: R) -> Self {
        Self { from, started: false, head: vec![] }
    }

    fn take(&mut self, n: usize) -> std::io::Result<Vec<u8>> {
        let mut b = vec![0; n];
        self.from.read_exact(&mut b)?;
        Ok(b)
    }

    /// O próximo quadro (inteiro?), em Annex B.
    fn next(&mut self) -> std::io::Result<(bool, Bytes)> {
        if !self.started {
            self.take(13)?;
            self.started = true;
        }
        loop {
            let tag = self.take(11)?;
            let body = self.take(u32::from_be_bytes([0, tag[1], tag[2], tag[3]]) as usize)?;
            self.take(4)?;
            if tag[0] != 9 || body.len() < 5 {
                continue;
            }
            let key = body[0] >> 4 == 1;
            match body[1] {
                0 => self.head = parameter_sets(&body[5..]),
                1 => {
                    let mut out = if key { self.head.clone() } else { vec![] };
                    let mut rest = &body[5..];
                    while let Some((n, tail)) = rest.split_first_chunk::<4>() {
                        let n = (u32::from_be_bytes(*n) as usize).min(tail.len());
                        out.extend([0, 0, 0, 1]);
                        out.extend(&tail[..n]);
                        rest = &tail[n..];
                    }
                    return Ok((key, out.into()));
                }
                _ => {}
            }
        }
    }
}

/// SPS e PPS do cabeçalho `avcC`, em Annex B.
fn parameter_sets(avcc: &[u8]) -> Vec<u8> {
    let mut out = vec![];
    let mut at = 5;
    for mask in [0x1F, 0xFF] {
        let Some(count) = avcc.get(at) else { break };
        at += 1;
        for _ in 0..count & mask {
            let Some(n) = avcc.get(at..at + 2).map(|n| u16::from_be_bytes([n[0], n[1]]) as usize) else { return out };
            let Some(set) = avcc.get(at + 2..at + 2 + n) else { return out };
            out.extend([0, 0, 0, 1]);
            out.extend(set);
            at += 2 + n;
        }
    }
    out
}

// ---------- As telas abertas ----------

#[allow(clippy::large_enum_variant)]
enum Note {
    State(LiveState),
    Settings(Settings, ScreenQuality),
    Stop,
}

/// Um celular recebendo vídeo.
#[derive(Clone)]
struct Open {
    /// Cada ligação tem o seu número: o mesmo celular pode voltar antes de a antiga acabar.
    conn: u64,
    id: String,
    notes: mpsc::Sender<Note>,
}

static OPEN: Mutex<Vec<Open>> = Mutex::new(vec![]);
static CONN: AtomicU64 = AtomicU64::new(0);

/// Quem o servidor chama quando um celular entra no modo tela.
pub fn source(app: &AppHandle) -> ScreenFn {
    let app = app.clone();
    Arc::new(move |id, cable| start(&app, id, cable))
}

fn config(app: &AppHandle, id: &str) -> Option<OutputConfig> {
    crate::screens::outputs(&app.state::<AppState>()).into_iter().find(|o| o.id == id && o.network && o.role == OutputRole::Presentation)
}

fn settings(app: &AppHandle, cfg: &OutputConfig) -> Settings {
    Settings { audible: false, mirror_fps: 0, max_height: None, ..crate::native::settings_for(app, cfg) }
}

fn start(app: &AppHandle, id: &str, cable: bool) -> Result<ScreenVideo, String> {
    let cfg = config(app, id).ok_or("esta tela não é em vídeo")?;
    let (tx, rx) = mpsc::channel();
    let conn = CONN.fetch_add(1, Relaxed);
    {
        let mut open = OPEN.lock().map_err(|e| e.to_string())?;
        // O mesmo celular de novo (caiu, ou trocou o Wi-Fi pelo cabo): a linha antiga sai.
        for old in open.extract_if(.., |o| o.id == id) {
            let _ = old.notes.send(Note::Stop);
        }
        if open.len() >= MAX_PHONES {
            return Err(format!("já há {MAX_PHONES} celulares recebendo o telão em vídeo"));
        }
        open.push(Open { conn, id: id.to_string(), notes: tx.clone() });
    }
    let (frames_tx, frames) = channel::channel(32);
    let flow = Arc::new(Flow::new(cable));
    let engine = app.state::<AppState>().engine.clone();
    let mut states = engine.subscribe();
    let (first, quality) = (states.borrow_and_update().clone(), cfg.quality);
    let set = settings(app, &cfg);
    tauri::async_runtime::spawn(async move {
        while states.changed().await.is_ok() {
            let st = states.borrow_and_update().clone();
            if tx.send(Note::State(st)).is_err() {
                break;
            }
        }
    });
    let (app, id, pace) = (app.clone(), id.to_string(), flow.clone());
    std::thread::Builder::new()
        .name(format!("lumen-celular-{id}"))
        .spawn(move || {
            tracing::debug!(target: "lumen::telao", "“{}” em vídeo ({})", cfg.name, if cable { "cabo" } else { "Wi-Fi" });
            match gpu(&app) {
                Ok(gpu) => {
                    let out = Output::new(gpu.clone(), set, crate::native::camera_opener(app));
                    run(&id, out, gpu, quality, first, rx, frames_tx, pace);
                }
                Err(e) => tracing::warn!("tela do celular: a placa de vídeo não abriu: {e}"),
            }
            if let Ok(mut open) = OPEN.lock() {
                open.retain(|o| o.conn != conn);
            }
            tracing::debug!(target: "lumen::telao", "“{}” em vídeo: fechou", cfg.name);
        })
        .map_err(|e| e.to_string())?;
    Ok(ScreenVideo { frames, flow })
}

/// Configurações mudaram.
pub fn refresh(app: &AppHandle) {
    let open = OPEN.lock().map(|o| o.clone()).unwrap_or_default();
    for o in open {
        let _ = o.notes.send(match config(app, &o.id) {
            Some(cfg) => Note::Settings(settings(app, &cfg), cfg.quality),
            None => Note::Stop,
        });
    }
}

/// A placa das telas de celular, aberta enquanto houver uma.
fn gpu(app: &AppHandle) -> Result<Arc<Gpu>, String> {
    static GPU: Mutex<Weak<Gpu>> = Mutex::new(Weak::new());
    let mut slot = GPU.lock().map_err(|e| e.to_string())?;
    if let Some(g) = slot.upgrade() {
        return Ok(g);
    }
    let mut why = String::new();
    for b in [crate::native::backends(app), Some(wgpu::Backends::all())] {
        match Gpu::new(lumen_render::instance_with(b), None) {
            // Pelo processador não compensa: o celular usa a página.
            Ok(g) if g.is_software() => why = "sem placa de vídeo".into(),
            Ok(g) => {
                let g = Arc::new(g);
                *slot = Arc::downgrade(&g);
                return Ok(g);
            }
            Err(e) => why = e.to_string(),
        }
    }
    Err(why)
}

/// Sem cena escolhida só para este celular, ele mostra a do telão.
fn with_scene(mut st: LiveState, id: &str) -> LiveState {
    if !st.buses.iter().any(|b| b.output == id) {
        if let Some(mut b) = st.buses.iter().find(|b| b.output == "main").cloned() {
            b.output = id.to_string();
            st.buses.push(b);
        }
    }
    st
}

#[allow(clippy::too_many_arguments)]
fn run(
    id: &str,
    mut out: Output,
    gpu: Arc<Gpu>,
    quality: ScreenQuality,
    first: LiveState,
    notes: mpsc::Receiver<Note>,
    frames: channel::Sender<ScreenFrame>,
    flow: Arc<Flow>,
) {
    let period = Duration::from_secs_f64(1.0 / FPS as f64);
    let ahead = if flow.cable() { AHEAD.0 } else { AHEAD.1 };
    let mut rate = Rate::new(quality, flow.cable(), chip().load(Relaxed));
    let mut level = rate.now();
    let fit = |out: &mut Output, h: u32| {
        let w = h * 16 / 9;
        out.resize(w, h);
        // A cópia não segura o ritmo: quem segura é este laço.
        Mirror::sized(gpu.clone(), w, h, 250)
    };
    let mut copy = fit(&mut out, level.0);
    out.set_state(with_scene(first, id));
    let mut enc: Option<Encoder> = None;
    let mut broken = 0;
    // A última imagem, se ela ainda não entrou no compressor, e quantas vezes ainda repetir.
    let (mut pic, mut unsent, mut again): (Option<Arc<Vec<u8>>>, bool, u8) = (None, false, 0);
    let mut pushed = Instant::now();
    let (mut dirty, mut next, mut wait) = (true, Instant::now(), Duration::ZERO);
    let (mut sent, mut skipped, mut second) = (0, 0, Instant::now());
    // Quadros inteiros pedidos neste segundo: pedir sem parar é sinal de que não chegam.
    let mut keys = 0;
    loop {
        let got = match notes.recv_timeout(wait) {
            Ok(n) => Some(n),
            Err(mpsc::RecvTimeoutError::Timeout) => None,
            Err(mpsc::RecvTimeoutError::Disconnected) => return,
        };
        if frames.is_closed() {
            return;
        }
        for n in got.into_iter().chain(notes.try_iter()) {
            dirty = true;
            match n {
                Note::Stop => return,
                Note::State(st) => out.set_state(with_scene(st, id)),
                Note::Settings(set, q) => {
                    out.set_settings(set);
                    if q != rate.quality {
                        rate = Rate::new(q, rate.cable, rate.chip);
                    }
                }
            }
        }
        if flow.held() {
            wait = Duration::from_millis(30);
            continue;
        }
        if second.elapsed() >= Duration::from_secs(1) {
            rate.second(sent, skipped, flow.weak() || keys > 0);
            (sent, skipped, second, keys) = (0, 0, Instant::now(), 0);
        }
        // O compressor morreu: pela placa sem nenhum quadro, passa para o processador.
        if let Some(e) = enc.as_ref().filter(|e| e.ended.load(Relaxed)) {
            broken = if e.worked.load(Relaxed) { 0 } else { broken + 1 };
            if broken > 0 && rate.chip {
                tracing::warn!("tela do celular: a placa NVIDIA não comprimiu, vai no processador");
                chip().store(false, Relaxed);
                (rate.chip, broken) = (false, 0);
            } else if broken > 3 {
                tracing::warn!("tela do celular: o ffmpeg não comprimiu");
                return;
            }
            enc = None;
        }
        if rate.now() != level {
            if rate.now().0 != level.0 {
                copy = fit(&mut out, rate.now().0);
                pic = None;
            }
            level = rate.now();
            tracing::debug!(target: "lumen::telao", "tela “{id}”: {}p, {} kbit/s", level.0, level.1 / 1000);
            enc = None;
            dirty = true;
        }
        if flow.take_key() {
            enc = None;
            keys += 1;
        }
        if enc.is_none() {
            match Encoder::open(level, rate.chip, frames.clone(), flow.clone()) {
                Ok(e) => enc = Some(e),
                Err(e) => {
                    tracing::warn!("tela do celular: o ffmpeg não abriu: {e}");
                    return;
                }
            }
            (unsent, again) = (pic.is_some(), SETTLE.0);
        }
        if let Some(p) = copy.take() {
            (pic, unsent, again) = (Some(Arc::new(p)), true, SETTLE.0);
        }
        let now = Instant::now();
        // Sem imagem ainda (acabou de abrir, ou mudou de tamanho), não há o que repetir.
        if !unsent && again > 0 && pic.is_some() && flow.waiting() <= ahead && now >= pushed + SETTLE.1 {
            (unsent, again) = (true, again - 1);
        }
        if let (true, Some(p), Some(e)) = (unsent, &pic, &enc) {
            if e.push(p) {
                (unsent, pushed) = (false, now);
                sent += 1;
            }
        }
        // ----- desenhar -----
        let idle = out.idle();
        if (dirty || idle.is_none() || copy.wants_draw(now)) && !copy.reading() && !unsent && now >= next {
            if flow.waiting() > ahead {
                skipped += 1;
                (next, wait) = (now + period, Duration::ZERO);
            } else {
                wait = match out.render_to(&mut copy) {
                    Wake::Now => Duration::ZERO,
                    Wake::In(d) => d,
                    Wake::Idle => Duration::from_secs(1),
                };
                dirty = false;
                next = (next + period).max(now);
            }
        } else {
            wait = idle.unwrap_or(Duration::ZERO);
        }
        let now = Instant::now();
        if copy.reading() || unsent {
            wait = Duration::from_millis(2);
        } else {
            if again > 0 && pic.is_some() {
                wait = wait.min((pushed + SETTLE.1).saturating_duration_since(now));
            }
            // Algo mudou e ainda não deu a hora do próximo quadro.
            if dirty {
                wait = Duration::ZERO;
            }
            wait = wait.max(next.saturating_duration_since(now));
        }
        wait = wait.min(Duration::from_millis(250));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lumen_core::engine::Command;
    use lumen_core::{Db, Engine};

    #[test]
    fn auto_goes_down_and_comes_back() {
        let mut r = Rate::new(ScreenQuality::Auto, false, true);
        assert_eq!(r.now(), LADDER[2]);
        (0..8).for_each(|_| r.second(30, 0, false));
        assert_eq!(r.now(), LADDER[3], "rede boa: 1080p");
        (0..2).for_each(|_| r.second(10, 20, false));
        assert_eq!(r.now(), LADDER[2], "rede ruim: desce");
        (0..15).for_each(|_| r.second(30, 0, false));
        assert_eq!(r.now(), LADDER[2], "subir não deu certo: espera mais");
        (0..20).for_each(|_| r.second(0, 0, false));
        assert_eq!(r.now(), LADDER[2], "tela parada não conta");
        r.second(30, 0, false);
        assert_eq!(r.now(), LADDER[3]);
        assert_eq!(Rate::new(ScreenQuality::Auto, true, true).now(), CABLE);
        assert_eq!(Rate::new(ScreenQuality::P1080, true, false).now().0, 720, "sem placa que comprima");
    }

    fn ffmpeg() -> bool {
        lumen_core::tools::command("ffmpeg").arg("-version").output().is_ok_and(|o| o.status.success())
    }

    /// A imagem que o celular veria (RGB) no fim destes quadros.
    fn decoded(frames: &[ScreenFrame]) -> Vec<u8> {
        let mut c = lumen_core::tools::command("ffmpeg")
            .args(["-loglevel", "error", "-f", "h264", "-i", "pipe:0", "-pix_fmt", "rgb24", "-f", "rawvideo", "pipe:1"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let (mut input, all) = (c.stdin.take().unwrap(), frames.iter().flat_map(|f| f.data.to_vec()).collect::<Vec<u8>>());
        std::thread::spawn(move || input.write_all(&all));
        let out = c.wait_with_output().unwrap().stdout;
        let one = frames[0].width as usize * frames[0].height as usize * 3;
        assert_eq!(out.len(), one * frames.len(), "um quadro por pacote");
        out[out.len() - one..].to_vec()
    }

    /// Cada imagem sai na hora, com as cores certas, pela placa (se houver) e pelo processador.
    #[test]
    fn every_picture_comes_out_right_away() {
        if !ffmpeg() {
            return;
        }
        for chip in [false, chip().load(Relaxed)] {
            let (tx, mut rx) = channel::channel(32);
            let e = Encoder::open((720, 4_000_000), chip, tx, Arc::new(Flow::new(false))).unwrap();
            let pic = Arc::new([200u8, 60, 30, 255].repeat(1280 * 720));
            let mut got = vec![];
            for n in 0..5 {
                assert!(e.push(&pic));
                let t = Instant::now();
                got.push(rx.blocking_recv().unwrap());
                assert!(n == 0 || t.elapsed() < Duration::from_millis(100), "quadro {n}: {:?}", t.elapsed());
            }
            assert!(got[0].key && !got[4].key);
            let px = decoded(&got);
            let mid = (360 * 1280 + 640) * 3;
            for (a, b) in px[mid..mid + 3].iter().zip([200, 60, 30]) {
                assert!(a.abs_diff(b) <= 6, "placa {chip}: {:?}", &px[mid..mid + 3]);
            }
        }
    }

    /// Desenha, para quando nada muda, recomeça com um quadro inteiro e espera o celular lento.
    #[test]
    fn draws_only_what_the_phone_can_show() {
        if !ffmpeg() {
            return;
        }
        let Ok(gpu) = Gpu::new(lumen_render::instance(), None).map(Arc::new) else { return };
        let engine = Engine::new(Db::open_in_memory().unwrap());
        let state = || engine.snapshot();
        let out = Output::new(gpu.clone(), Settings { mirror_fps: 0, ..Default::default() }, Box::new(|_| None));
        let (tx, mut rx) = channel::channel(32);
        let (notes, inbox) = mpsc::channel();
        let flow = Arc::new(Flow::new(false));
        flow.restart();
        let (first, pace) = (state(), flow.clone());
        let t = std::thread::spawn(move || run("cel-a", out, gpu, ScreenQuality::P720, first, inbox, tx, pace));
        let mut until = |ms: u64, ack: bool| {
            let end = Instant::now() + Duration::from_millis(ms);
            let mut got: Vec<ScreenFrame> = vec![];
            while Instant::now() < end {
                match rx.try_recv() {
                    Ok(f) => {
                        if ack {
                            flow.saw(f.seq);
                        }
                        got.push(f);
                    }
                    Err(_) => std::thread::sleep(Duration::from_millis(2)),
                }
            }
            got
        };
        let got = until(4000, true);
        assert!(got.first().is_some_and(|f| f.key && (f.width, f.height) == (1280, 720)), "{} quadros", got.len());
        assert_eq!(until(500, true).len(), 0, "parado, não manda nada");
        // Algo mudou: chega logo, sem ser um quadro inteiro.
        engine.apply(Command::SetMode { mode: lumen_core::model::OutputMode::Logo }).unwrap();
        notes.send(Note::State(state())).unwrap();
        let got = until(400, true);
        assert!(!got.is_empty() && got.iter().all(|f| !f.key), "{} quadros", got.len());
        // O celular perdeu um quadro e pede um inteiro.
        flow.restart();
        assert!(until(1500, true).first().is_some_and(|f| f.key));
        // O celular não mostra nada: para de mandar.
        for n in 0..40 {
            let mode = if n % 2 == 0 { lumen_core::model::OutputMode::Black } else { lumen_core::model::OutputMode::Normal };
            engine.apply(Command::SetMode { mode }).unwrap();
            notes.send(Note::State(state())).unwrap();
            until(40, false);
        }
        assert!(flow.waiting() <= AHEAD.1 + 3, "{} na fila", flow.waiting());
        notes.send(Note::Stop).unwrap();
        t.join().unwrap();
    }

    /// Demorou para ligar, e depois a qualidade Auto sobe para 1080p: a imagem continua.
    #[test]
    fn keeps_going_when_the_size_changes() {
        if !ffmpeg() || !chip().load(Relaxed) {
            return;
        }
        let Ok(gpu) = Gpu::new(lumen_render::instance(), None).map(Arc::new) else { return };
        let engine = Engine::new(Db::open_in_memory().unwrap());
        let out = Output::new(gpu.clone(), Settings { mirror_fps: 0, ..Default::default() }, Box::new(|_| None));
        let (tx, mut rx) = channel::channel(32);
        let (notes, inbox) = mpsc::channel();
        let flow = Arc::new(Flow::new(false));
        flow.wait_link();
        let (first, pace) = (engine.snapshot(), flow.clone());
        let t = std::thread::spawn(move || run("cel-a", out, gpu, ScreenQuality::Auto, first, inbox, tx, pace));
        std::thread::sleep(Duration::from_millis(500));
        assert!(rx.try_recv().is_err(), "ainda não ligou");
        flow.restart();
        let (start, mut heights, mut last) = (Instant::now(), vec![], Instant::now());
        let mut n = 0;
        while start.elapsed() < Duration::from_secs(13) {
            n += 1;
            let mode = if n % 2 == 0 { lumen_core::model::OutputMode::Black } else { lumen_core::model::OutputMode::Logo };
            engine.apply(Command::SetMode { mode }).unwrap();
            notes.send(Note::State(engine.snapshot())).unwrap();
            std::thread::sleep(Duration::from_millis(40));
            while let Ok(f) = rx.try_recv() {
                flow.saw(f.seq);
                last = Instant::now();
                if heights.last() != Some(&f.height) {
                    heights.push(f.height);
                }
            }
        }
        assert!(last.elapsed() < Duration::from_secs(1), "parou há {:?}, {heights:?}", last.elapsed());
        assert_eq!(heights, [720, 1080]);
        notes.send(Note::Stop).unwrap();
        t.join().unwrap();
    }
}
