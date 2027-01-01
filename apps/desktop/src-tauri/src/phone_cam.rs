//! Câmera do celular em H.264: o chip do celular comprime, o ffmpeg abre aqui e a imagem vai sem
//! compressão ao telão (`raw.rs`). Antes o celular mandava uma foto JPEG por quadro, feita pelo
//! processador dele, e a imagem travava.

use std::io::{Read, Write};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::mpsc::{sync_channel, SyncSender, TrySendError};
use std::sync::Arc;
use std::time::{Duration, Instant};

use lumen_frames::Raw;
use lumen_server::{Bytes, VideoFormat, VideoSink};

use crate::raw::{Feed, Preview};

/// Quadros esperando o ffmpeg (meio segundo). Passou disso, pula até a próxima imagem inteira.
const QUEUE: usize = 15;
/// Sem imagem por este tempo, mandando quadros: não abriu.
const PATIENCE: Duration = Duration::from_secs(5);
/// Marca de "quadro novo" do H.264. Sem ela o ffmpeg só solta um quadro quando o seguinte chega.
const NEXT_FRAME: [u8; 6] = [0, 0, 0, 1, 9, 0xF0];

pub fn decoder() -> lumen_server::DecoderFn {
    Arc::new(|camera, copies| Box::new(PhoneCam { feed: Arc::new(Feed::on(camera, copies, Preview::new(false))), run: None }))
}

struct PhoneCam {
    feed: Arc<Feed>,
    run: Option<Run>,
}

/// Um ffmpeg aberto.
struct Run {
    child: Child,
    tx: SyncSender<Bytes>,
    /// Pulando até um quadro inteiro (o primeiro, ou depois de atrasar).
    skip: bool,
    ended: Arc<AtomicBool>,
    seen: Arc<AtomicBool>,
    since: Option<Instant>,
}

impl VideoSink for PhoneCam {
    fn start(&mut self, f: VideoFormat) -> bool {
        self.run = None;
        match Run::open(f, self.feed.clone()) {
            Ok(r) => self.run = Some(r),
            Err(e) => tracing::warn!("câmera do celular: o ffmpeg não abriu: {e}"),
        }
        self.run.is_some()
    }

    fn push(&mut self, frame: Bytes) {
        if let Some(r) = &mut self.run {
            r.push(frame);
        }
    }

    fn failed(&self) -> bool {
        self.run.as_ref().is_none_or(|r| {
            r.ended.load(Relaxed) || (!r.seen.load(Relaxed) && r.since.is_some_and(|t| t.elapsed() > PATIENCE))
        })
    }
}

impl Run {
    fn open(f: VideoFormat, feed: Arc<Feed>) -> std::io::Result<Self> {
        let (w, h) = if f.rotation % 180 == 90 { (f.height, f.width) } else { (f.width, f.height) };
        let turn = match f.rotation {
            90 => "transpose=1,",
            180 => "hflip,vflip,",
            270 => "transpose=2,",
            _ => "",
        };
        // As cores da câmera do Android: BT.601, de 0 a 255, diga o arquivo o que disser.
        let filter = format!("{turn}scale=in_range=pc:in_color_matrix=bt601,format=bgr0");
        let mut cmd = Command::new(lumen_core::tools::program("ffmpeg"));
        cmd.args(["-hide_banner", "-loglevel", "error", "-fflags", "nobuffer", "-flags", "low_delay"])
            // Sem threads por quadro: cada uma atrasa um quadro.
            .args(["-thread_type", "slice", "-probesize", "32", "-analyzeduration", "0", "-f", "h264", "-i", "pipe:0"])
            .args(["-an", "-vf", &filter, "-fps_mode", "passthrough", "-flush_packets", "1", "-f", "rawvideo", "pipe:1"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x0800_0000); // sem janela de console
        }
        let mut child = cmd.spawn()?;
        let (Some(mut input), Some(mut output)) = (child.stdin.take(), child.stdout.take()) else {
            return Err(std::io::Error::other("sem entrada ou saída"));
        };
        tracing::debug!(target: "lumen::camera", "câmera do celular em H.264: {}×{}, girar {}°", f.width, f.height, f.rotation);
        let (tx, rx) = sync_channel::<Bytes>(QUEUE);
        let (ended, seen) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicBool::new(false)));
        std::thread::Builder::new().name("camera-entra".into()).spawn(move || {
            for b in rx {
                if input.write_all(&b).and_then(|_| input.write_all(&NEXT_FRAME)).and_then(|_| input.flush()).is_err() {
                    return;
                }
            }
        })?;
        let (e, s) = (ended.clone(), seen.clone());
        std::thread::Builder::new().name("camera-sai".into()).spawn(move || {
            let stride = w as usize * 4;
            loop {
                let mut data = vec![0; stride * h as usize];
                if output.read_exact(&mut data).is_err() {
                    break;
                }
                s.store(true, Relaxed);
                feed.push(Arc::new(Raw { w, h, stride, start: 0, data }));
            }
            e.store(true, Relaxed);
        })?;
        Ok(Self { child, tx, skip: true, ended, seen, since: None })
    }

    fn push(&mut self, frame: Bytes) {
        if self.skip && !whole(&frame) {
            return;
        }
        self.since.get_or_insert_with(Instant::now);
        self.skip = matches!(self.tx.try_send(frame), Err(TrySendError::Full(_)));
    }
}

impl Drop for Run {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// O quadro abre sozinho, sem os de antes (tem uma parte do tipo 5, IDR)?
fn whole(frame: &[u8]) -> bool {
    frame.windows(4).any(|w| w[..3] == [0, 0, 1] && w[3] & 0x1F == 5)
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
        assert!(cam.start(VideoFormat { width: 640, height: 360, rotation: 90 }));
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

    #[test]
    fn garbage_is_reported_as_failed() {
        let (tx, _rx) = watch::channel(Bytes::new());
        let mut cam = decoder()("cel-lixo", tx);
        if !cam.start(VideoFormat { width: 640, height: 360, rotation: 0 }) {
            return eprintln!("sem ffmpeg, pulando");
        }
        let t = Instant::now();
        while !cam.failed() {
            assert!(t.elapsed() < Duration::from_secs(8));
            cam.push(Bytes::from_static(&[0, 0, 0, 1, 0x65, 1, 2, 3]));
            std::thread::sleep(Duration::from_millis(33));
        }
    }
}
