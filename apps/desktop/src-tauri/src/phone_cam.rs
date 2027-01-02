//! Câmera do celular em H.264: o chip do celular comprime, o ffmpeg abre aqui e a imagem vai sem
//! compressão ao telão (`raw.rs`). Antes o celular mandava uma foto JPEG por quadro, feita pelo
//! processador dele, e a imagem travava.

use lumen_core::settings::ScreenOff;
use lumen_server::phone::{Phone, PhoneControl};
use std::io::{Read, Write};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::mpsc::{sync_channel, SyncSender, TrySendError};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use lumen_frames::Raw;
use lumen_server::{Bytes, SrtOffer, VideoCodec, VideoFormat, VideoSink};

use crate::raw::{Feed, Preview};

/// Quadros esperando o ffmpeg (meio segundo). Passou disso, pula até a próxima imagem inteira.
const QUEUE: usize = 15;
/// Sem imagem por este tempo, mandando quadros: não abriu.
const PATIENCE: Duration = Duration::from_secs(5);
/// Marca de "quadro novo" do H.264. Sem ela o ffmpeg só solta um quadro quando o seguinte chega.
const NEXT_FRAME: [u8; 6] = [0, 0, 0, 1, 9, 0xF0];

/// A placa NVIDIA decodifica? Perguntado uma vez: sem ela, o `-hwaccel cuda` derrubaria o ffmpeg.
fn nvidia() -> bool {
    static YES: OnceLock<bool> = OnceLock::new();
    *YES.get_or_init(|| {
        let yes = lumen_core::tools::command("ffmpeg")
            .args(["-hide_banner", "-loglevel", "error", "-init_hw_device", "cuda", "-f", "lavfi", "-i", "nullsrc=s=64x64:d=0.1", "-f", "null", "-"])
            .stdin(Stdio::null())
            .output()
            .is_ok_and(|o| o.status.success());
        tracing::debug!(target: "lumen::camera", "placa NVIDIA para a câmera do celular: {}", if yes { "sim" } else { "não" });
        yes
    })
}

pub fn decoder() -> lumen_server::DecoderFn {
    Arc::new(|camera, copies| {
        Box::new(PhoneCam { feed: Arc::new(Feed::on(camera, copies, Preview::new(false))), format: None, run: None })
    })
}

struct PhoneCam {
    feed: Arc<Feed>,
    format: Option<VideoFormat>,
    run: Option<Run>,
}

/// Um ffmpeg aberto.
struct Run {
    /// Decodifica na placa NVIDIA.
    gpu: bool,
    child: Arc<Mutex<Child>>,
    /// Os quadros que chegam pelo WebSocket. Por SRT o ffmpeg recebe direto, e não há.
    tx: Option<SyncSender<Bytes>>,
    codec: VideoCodec,
    /// Pulando até um quadro inteiro (o primeiro, ou depois de atrasar).
    skip: bool,
    /// Desligado de propósito: não abre de novo.
    stop: Arc<AtomicBool>,
    ended: Arc<AtomicBool>,
    seen: Arc<AtomicBool>,
    since: Option<Instant>,
}

impl VideoSink for PhoneCam {
    fn start(&mut self, f: VideoFormat) -> bool {
        self.format = Some(f);
        // A placa só com H.264: o VP8 é pouco usado e vai no processador.
        self.open(f.codec == VideoCodec::H264 && nvidia(), None)
    }

    fn listen(&mut self, f: VideoFormat) -> Option<SrtOffer> {
        self.format = Some(f);
        self.run = None;
        // Uma porta livre; o ffmpeg a abre em seguida.
        let port = std::net::UdpSocket::bind("0.0.0.0:0").ok()?.local_addr().ok()?.port();
        let offer = SrtOffer { port, key: lumen_core::pairing::new_secret() };
        self.open(nvidia(), Some(&offer)).then_some(offer)
    }

    fn push(&mut self, frame: Bytes) {
        // A placa não deu conta deste vídeo: passa para o processador.
        if self.run.as_ref().is_some_and(|r| r.gpu && r.tx.is_some() && r.ended.load(Relaxed) && !r.seen.load(Relaxed)) {
            tracing::warn!("câmera do celular: a placa NVIDIA não abriu o vídeo, vai no processador");
            self.open(false, None);
        }
        if let Some(r) = &mut self.run {
            r.push(frame);
        }
    }

    fn failed(&self) -> bool {
        self.run.as_ref().is_none_or(|r| {
            let quiet = !r.seen.load(Relaxed);
            // O ffmpeg da placa que fechou sem imagem ainda vai ser trocado pelo do processador.
            (r.ended.load(Relaxed) && !(r.gpu && quiet)) || (quiet && r.since.is_some_and(|t| t.elapsed() > PATIENCE))
        })
    }
}

impl PhoneCam {
    fn open(&mut self, gpu: bool, srt: Option<&SrtOffer>) -> bool {
        self.run = None;
        let Some(f) = self.format else { return false };
        match Run::open(f, self.feed.clone(), gpu, srt) {
            Ok(r) => self.run = Some(r),
            Err(e) => tracing::warn!("câmera do celular: o ffmpeg não abriu: {e}"),
        }
        self.run.is_some()
    }
}

/// O ffmpeg que lê o H.264 de `input` e solta a imagem sem compressão.
fn ffmpeg(f: VideoFormat, input: &str, gpu: bool) -> Command {
    let turn = match f.rotation {
        90 => "transpose=1,",
        180 => "hflip,vflip,",
        270 => "transpose=2,",
        _ => "",
    };
    // As cores da câmera do Android: BT.601, de 0 a 255, diga o arquivo o que disser.
    // O tamanho é fixado: o WebRTC encolhe a imagem sozinho quando a rede piora.
    // O que sai da placa é NV12, que converte devagar para BGR: passa antes por YUV420P.
    let planar = if gpu { "format=nv12,format=yuv420p," } else { "" };
    let (w, h) = upright(f);
    let filter = format!("{planar}{turn}scale={w}:{h}:in_range=pc:in_color_matrix=bt601,format=bgr0");
    let mut cmd = lumen_core::tools::command("ffmpeg");
    cmd.args(["-hide_banner", "-loglevel", "error", "-fflags", "nobuffer", "-flags", "low_delay"])
        .args(if gpu { &["-hwaccel", "cuda"][..] } else { &[] })
        // Sem threads por quadro: cada uma atrasa um quadro.
        .args(["-thread_type", "slice", "-probesize", "32", "-analyzeduration", "0"])
        .args(["-f", if f.codec == VideoCodec::Vp8 { "ivf" } else { "h264" }, "-i", input])
        .args(["-an", "-vf", &filter, "-fps_mode", "passthrough", "-flush_packets", "1", "-f", "rawvideo", "pipe:1"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    cmd
}

impl Run {
    fn open(f: VideoFormat, feed: Arc<Feed>, mut gpu: bool, srt: Option<&SrtOffer>) -> std::io::Result<Self> {
        let (w, h) = upright(f);
        // Por SRT o próprio ffmpeg escuta, e o que demorar mais de 120 ms é largado.
        let input = match srt {
            Some(o) => format!("srt://0.0.0.0:{}?mode=listener&latency=120000&passphrase={}", o.port, o.key),
            None => "pipe:0".into(),
        };
        let mut child = ffmpeg(f, &input, gpu).spawn()?;
        let (Some(mut to), Some(mut output)) = (child.stdin.take(), child.stdout.take()) else {
            return Err(std::io::Error::other("sem entrada ou saída"));
        };
        tracing::debug!(target: "lumen::camera", "câmera do celular em H.264{}: {}×{}, girar {}°", if srt.is_some() { " por SRT" } else { "" }, f.width, f.height, f.rotation);
        let tx = match srt {
            Some(_) => None,
            None => {
                let (tx, rx) = sync_channel::<Bytes>(QUEUE);
                let codec = f.codec;
                std::thread::Builder::new().name("camera-entra".into()).spawn(move || {
                    if codec == VideoCodec::Vp8 && to.write_all(&ivf_header(w, h)).is_err() {
                        return;
                    }
                    for (n, b) in rx.into_iter().enumerate() {
                        // O VP8 solto não diz onde o quadro acaba: vai em IVF, com o tamanho antes.
                        let sent = match codec {
                            VideoCodec::H264 => to.write_all(&b).and_then(|_| to.write_all(&NEXT_FRAME)),
                            VideoCodec::Vp8 => to.write_all(&ivf_frame(b.len(), n as u64)).and_then(|_| to.write_all(&b)),
                        };
                        if sent.and_then(|_| to.flush()).is_err() {
                            return;
                        }
                    }
                })?;
                Some(tx)
            }
        };
        let child = Arc::new(Mutex::new(child));
        let (stop, ended, seen) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicBool::new(false)), Arc::new(AtomicBool::new(false)));
        let (running, stopped, e, s) = (child.clone(), stop.clone(), ended.clone(), seen.clone());
        let again = srt.is_some();
        std::thread::Builder::new().name("camera-sai".into()).spawn(move || {
            let stride = w as usize * 4;
            // Seguidas sem nenhuma imagem: depois de algumas, desiste.
            let mut empty = 0;
            loop {
                let mut got = false;
                loop {
                    let mut data = vec![0; stride * h as usize];
                    if output.read_exact(&mut data).is_err() {
                        break;
                    }
                    got = true;
                    s.store(true, Relaxed);
                    feed.push(Arc::new(Raw { w, h, stride, start: 0, data }));
                }
                empty = if got { 0 } else { empty + 1 };
                // Por SRT, o ffmpeg fecha quando o celular desconecta: abre outro para ele voltar.
                if !again || empty > 5 {
                    break;
                }
                gpu &= got;
                std::thread::sleep(Duration::from_millis(300));
                let Ok(mut child) = running.lock() else { break };
                if stopped.load(Relaxed) {
                    break;
                }
                let _ = child.wait();
                let Ok(mut new) = ffmpeg(f, &input, gpu).spawn() else { break };
                let Some(out) = new.stdout.take() else { break };
                (*child, output) = (new, out);
            }
            e.store(true, Relaxed);
        })?;
        Ok(Self { gpu, child, tx, codec: f.codec, skip: true, stop, ended, seen, since: None })
    }

    fn push(&mut self, frame: Bytes) {
        let Some(tx) = &self.tx else { return };
        // No VP8, o primeiro bit diz se o quadro abre sozinho.
        let opens = match self.codec {
            VideoCodec::H264 => whole(&frame),
            VideoCodec::Vp8 => frame.first().is_some_and(|b| b & 1 == 0),
        };
        if self.skip && !opens {
            return;
        }
        self.since.get_or_insert_with(Instant::now);
        self.skip = matches!(tx.try_send(frame), Err(TrySendError::Full(_)));
    }
}

impl Drop for Run {
    fn drop(&mut self) {
        if let Ok(mut child) = self.child.lock() {
            self.stop.store(true, Relaxed);
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

/// O tamanho da imagem já girada.
fn upright(f: VideoFormat) -> (u32, u32) {
    if f.rotation % 180 == 90 { (f.height, f.width) } else { (f.width, f.height) }
}

fn ivf_header(w: u32, h: u32) -> [u8; 32] {
    let mut b = [0; 32];
    b[..4].copy_from_slice(b"DKIF");
    b[6] = 32;
    b[8..12].copy_from_slice(b"VP80");
    b[12..14].copy_from_slice(&(w as u16).to_le_bytes());
    b[14..16].copy_from_slice(&(h as u16).to_le_bytes());
    b[16] = 30;
    b[20] = 1;
    b
}

fn ivf_frame(len: usize, n: u64) -> [u8; 12] {
    let mut b = [0; 12];
    b[..4].copy_from_slice(&(len as u32).to_le_bytes());
    b[4..].copy_from_slice(&n.to_le_bytes());
    b
}

/// O quadro abre sozinho, sem os de antes (tem uma parte do tipo 5, IDR)?
fn whole(frame: &[u8]) -> bool {
    frame.windows(4).any(|w| w[..3] == [0, 0, 1] && w[3] & 0x1F == 5)
}

/// Os celulares filmando agora e como cada um está.
#[tauri::command]
pub fn phone_list(st: tauri::State<crate::AppState>) -> Vec<Phone> {
    st.server.lock().ok().and_then(|s| s.as_ref().map(|s| s.phones())).unwrap_or_default()
}

/// Muda algo na câmera de um celular.
#[tauri::command]
pub fn phone_control(st: tauri::State<crate::AppState>, id: String, mut order: PhoneControl) -> Result<(), String> {
    if order.dark.is_some() {
        order.lock = Some(crate::load_general(&st.engine.db()).remote.screen_off == ScreenOff::Lock);
    }
    let sent = st.server.lock().ok().and_then(|s| s.as_ref().map(|s| s.control_phone(&id, order))).unwrap_or(false);
    sent.then_some(()).ok_or_else(|| "O celular não está conectado.".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use lumen_render::{Frame, FrameSource};
    use lumen_server::watch;

    /// Vídeo de teste quadro a quadro, como o celular manda: metade de cima vermelha, a de baixo azul.
    fn frames() -> Option<Vec<Bytes>> {
        let out = Command::new("ffmpeg")
            .args(["-hide_banner", "-loglevel", "error", "-f", "lavfi", "-i", "color=red:s=640x360:r=30,drawbox=y=180:h=180:color=blue:t=fill", "-t", "3"])
            .args(["-vf", "scale=out_range=pc:out_color_matrix=bt601,format=yuv420p", "-c:v", "libx264", "-preset", "ultrafast", "-tune", "zerolatency"])
            .args(["-g", "30", "-x264-params", "aud=1", "-f", "h264", "pipe:1"])
            .output()
            .ok()
            .filter(|o| o.status.success())?
            .stdout;
        let starts: Vec<usize> = (0..out.len().saturating_sub(5)).filter(|&i| out[i..i + 5] == [0, 0, 0, 1, 9]).collect();
        let ends = starts.iter().skip(1).copied().chain([out.len()]);
        // Sem a marca: o celular não a manda.
        Some(starts.iter().zip(ends).map(|(&a, b)| Bytes::copy_from_slice(&out[a + 6..b])).collect())
    }

    #[test]
    fn h264_reaches_the_telao_upright_and_without_delay() {
        let Some(frames) = frames() else { return eprintln!("sem ffmpeg, pulando") };
        assert!(frames.len() >= 88 && whole(&frames[0]) && !whole(&frames[1]));
        let (tx, rx) = watch::channel(Bytes::new());
        let mut cam = decoder()("cel-teste", tx);
        // Girado 90° no sentido horário: o vermelho de cima vai para a direita.
        assert!(cam.start(VideoFormat { width: 640, height: 360, rotation: 90, srt: false, codec: VideoCodec::H264 }));
        let mut r = crate::raw::open("cel-teste").unwrap();
        let (mut got, mut late, mut last) = (0, Duration::ZERO, None);
        for (i, f) in frames.iter().enumerate() {
            let t = Instant::now();
            cam.push(f.clone());
            while t.elapsed() < Duration::from_millis(33) {
                if let Some(Frame::Raw(f)) = r.poll() {
                    got += 1;
                    // Depois que o ffmpeg abriu, cada quadro sai antes de o seguinte entrar.
                    if i > 45 {
                        late = late.max(t.elapsed());
                    }
                    last = Some(f);
                }
                std::thread::sleep(Duration::from_millis(1));
            }
        }
        eprintln!("{got} de {} quadros, o mais lento em {late:?}", frames.len());
        assert!(!cam.failed() && got > 50, "{got} quadros (o primeiro segundo pode ficar de fora, enquanto o ffmpeg abre)");
        let f = last.unwrap();
        assert_eq!((f.w, f.h), (360, 640));
        let px = |x: usize| &f.pixels()[(320 * 360 + x) * 4..][..3];
        assert!(px(300)[2] > 240 && px(300)[0] < 15, "vermelho à direita: {:?}", px(300));
        assert!(px(60)[0] > 240 && px(60)[2] < 15, "azul à esquerda: {:?}", px(60));
        assert!(!rx.borrow().is_empty(), "a prévia recebe a cópia");

        drop(cam);
        let until = Instant::now() + Duration::from_secs(5);
        while !r.stale() {
            assert!(Instant::now() < until, "a câmera desligada continua");
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    /// A placa que não abre o vídeo não derruba a câmera: o processador assume.
    #[test]
    fn a_gpu_that_gives_up_hands_over_to_the_processor() {
        let Some(frames) = frames() else { return eprintln!("sem ffmpeg, pulando") };
        let (tx, _rx) = watch::channel(Bytes::new());
        let mut cam = PhoneCam {
            feed: Arc::new(Feed::on("cel-placa", tx, Preview::new(false))),
            format: Some(VideoFormat { width: 640, height: 360, rotation: 0, srt: false, codec: VideoCodec::H264 }),
            run: None,
        };
        assert!(cam.open(true, None));
        let r = cam.run.as_mut().unwrap();
        // Como se a placa tivesse fechado o ffmpeg sem entregar imagem.
        let _ = r.child.lock().unwrap().kill();
        let t = Instant::now();
        while !r.ended.load(Relaxed) {
            assert!(t.elapsed() < Duration::from_secs(5));
            std::thread::sleep(Duration::from_millis(5));
        }
        r.seen.store(false, Relaxed);
        assert!(!cam.failed(), "ainda vai tentar no processador");
        cam.push(frames[0].clone());
        assert!(!cam.run.as_ref().unwrap().gpu && !cam.failed());
    }

    /// Por SRT, como o celular: a imagem chega, e depois de cair ele consegue voltar.
    #[test]
    fn srt_reaches_the_telao_and_survives_a_reconnection() {
        let Some(frames) = frames() else { return eprintln!("sem ffmpeg, pulando") };
        let dir = tempfile::tempdir().unwrap();
        let video = dir.path().join("v.h264");
        std::fs::write(&video, frames.concat()).unwrap();
        let (tx, _rx) = watch::channel(Bytes::new());
        let mut cam = decoder()("cel-srt", tx);
        let offer = cam.listen(VideoFormat { width: 640, height: 360, rotation: 0, srt: true, codec: VideoCodec::H264 }).unwrap();
        let mut r = crate::raw::open("cel-srt").unwrap();
        let url = format!("srt://127.0.0.1:{}?mode=caller&latency=120000&pkt_size=1316&passphrase={}", offer.port, offer.key);
        for turn in 0..2 {
            let mut send = Command::new("ffmpeg")
                .args(["-hide_banner", "-loglevel", "error", "-re", "-f", "h264", "-i"])
                .arg(&video)
                .args(["-c", "copy", "-f", "h264", &url])
                .spawn()
                .unwrap();
            let (t, mut got) = (Instant::now(), 0);
            while got < 20 {
                assert!(t.elapsed() < Duration::from_secs(12), "vez {turn}: {got} quadros");
                got += usize::from(matches!(r.poll(), Some(Frame::Raw(_))));
                std::thread::sleep(Duration::from_millis(5));
            }
            let _ = send.wait();
            std::thread::sleep(Duration::from_secs(1));
            while r.poll().is_some() {}
        }
        assert!(!cam.failed());
    }

    /// VP8 (o WebRTC usa nos celulares sem H.264), encolhido no caminho: sai no tamanho pedido.
    #[test]
    fn vp8_from_webrtc_comes_out_at_the_asked_size() {
        let out = Command::new("ffmpeg")
            .args(["-hide_banner", "-loglevel", "error", "-f", "lavfi", "-i", "color=red:s=320x180:r=30", "-t", "2"])
            .args(["-c:v", "libvpx", "-deadline", "realtime", "-g", "30", "-f", "ivf", "pipe:1"])
            .output();
        let Some(out) = out.ok().filter(|o| o.status.success()).map(|o| o.stdout) else { return eprintln!("sem VP8, pulando") };
        let (mut frames, mut at) = (vec![], 32);
        while at + 12 <= out.len() {
            let n = u32::from_le_bytes(out[at..at + 4].try_into().unwrap()) as usize;
            frames.push(Bytes::copy_from_slice(&out[at + 12..at + 12 + n]));
            at += 12 + n;
        }
        let (tx, _rx) = watch::channel(Bytes::new());
        let mut cam = decoder()("cel-vp8", tx);
        assert!(cam.start(VideoFormat { width: 640, height: 360, rotation: 0, srt: false, codec: VideoCodec::Vp8 }));
        let mut r = crate::raw::open("cel-vp8").unwrap();
        let mut got = 0;
        for f in frames {
            cam.push(f);
            std::thread::sleep(Duration::from_millis(33));
            if let Some(Frame::Raw(f)) = r.poll() {
                assert_eq!((f.w, f.h), (640, 360));
                got += 1;
            }
        }
        assert!(!cam.failed() && got > 20, "{got} quadros");
    }

    #[test]
    fn garbage_is_reported_as_failed() {
        let (tx, _rx) = watch::channel(Bytes::new());
        let mut cam = decoder()("cel-lixo", tx);
        if !cam.start(VideoFormat { width: 640, height: 360, rotation: 0, srt: false, codec: VideoCodec::H264 }) {
            return eprintln!("sem ffmpeg, pulando");
        }
        let t = Instant::now();
        while !cam.failed() {
            // A placa e depois o processador: até duas esperas.
            assert!(t.elapsed() < Duration::from_secs(14));
            cam.push(Bytes::from_static(&[0, 0, 0, 1, 0x65, 1, 2, 3]));
            std::thread::sleep(Duration::from_millis(33));
        }
    }
}
