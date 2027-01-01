//! Quadros sem compressão das fontes deste computador (tela, janela e navegador embutido). O
//! telão pega a imagem direto daqui, como no OBS: comprimir em JPEG um quadro de 1080p leva mais
//! que o tempo dele. O JPEG continua existindo só para quem não está no telão (prévias da janela,
//! celulares e telas pela rede): menor, com menos quadros e só enquanto alguém assiste.

use std::collections::HashMap;
use std::sync::{Arc, Condvar, LazyLock, Mutex, Weak};
use std::time::{Duration, Instant};

use lumen_frames::{Image, Raw};
use lumen_server::{watch, Bytes};

/// Cópia para as prévias: tamanho máximo e o menor tempo entre duas.
#[derive(Clone, Copy)]
pub struct Preview {
    pub max_w: u32,
    pub max_h: u32,
    pub every: Duration,
}

impl Preview {
    pub fn new(light: bool) -> Self {
        if light {
            Self { max_w: 960, max_h: 540, every: Duration::from_millis(100) }
        } else {
            Self { max_w: 1280, max_h: 720, every: Duration::from_millis(66) }
        }
    }
}

/// Sem ninguém assistindo, a cópia só se renova de vez em quando (quem chega já vê uma imagem).
const UNWATCHED: Duration = Duration::from_secs(2);
/// Quem sempre segura o canal da cópia: a lista de fontes ligadas e o servidor.
const KEEPERS: usize = 2;

#[derive(Default)]
struct Last {
    seq: u64,
    frame: Option<Arc<Raw>>,
    closed: bool,
}

#[derive(Default)]
struct Slot {
    last: Mutex<Last>,
    fresh: Condvar,
}

/// Fontes ligadas agora, pelo id da câmera.
static SLOTS: LazyLock<Mutex<HashMap<String, Weak<Slot>>>> = LazyLock::new(Default::default);

/// O lado de quem captura. Ao soltar, a fonte acaba.
pub struct Feed {
    slot: Arc<Slot>,
}

impl Feed {
    /// `camera`: id da câmera no estado ao vivo. O canal devolvido traz as cópias em JPEG.
    pub fn new(camera: &str, preview: Preview) -> (Self, watch::Receiver<Bytes>) {
        let (tx, rx) = watch::channel(Bytes::new());
        (Self::start(camera, tx, preview, KEEPERS), rx)
    }

    /// As cópias vão por um canal que já existe (câmera do celular: só o servidor o segura).
    pub fn on(camera: &str, tx: watch::Sender<Bytes>, preview: Preview) -> Self {
        Self::start(camera, tx, preview, 1)
    }

    fn start(camera: &str, tx: watch::Sender<Bytes>, preview: Preview, keepers: usize) -> Self {
        let slot = Arc::new(Slot::default());
        if let Ok(mut m) = SLOTS.lock() {
            m.retain(|_, s| s.strong_count() > 0);
            m.insert(camera.into(), Arc::downgrade(&slot));
        }
        let s = slot.clone();
        let _ = std::thread::Builder::new().name("previa-fonte".into()).spawn(move || copies(&s, &tx, preview, keepers));
        Self { slot }
    }

    pub fn push(&self, frame: Arc<Raw>) {
        if let Ok(mut l) = self.slot.last.lock() {
            l.seq += 1;
            l.frame = Some(frame);
        }
        self.slot.fresh.notify_all();
    }
}

impl Drop for Feed {
    fn drop(&mut self) {
        if let Ok(mut l) = self.slot.last.lock() {
            l.closed = true;
        }
        self.slot.fresh.notify_all();
    }
}

/// Comprime o quadro mais novo para as prévias. O último de todos sempre sai.
fn copies(slot: &Slot, tx: &watch::Sender<Bytes>, p: Preview, keepers: usize) {
    let mut done = 0;
    let mut sent: Option<Instant> = None;
    loop {
        let frame = {
            let Ok(mut l) = slot.last.lock() else { return };
            loop {
                if l.closed {
                    return;
                }
                let gap = if tx.receiver_count() > keepers { p.every } else { UNWATCHED };
                let left = sent.map_or(Duration::ZERO, |t| gap.saturating_sub(t.elapsed()));
                // Alguém pode chegar durante a espera longa: confere de tempo em tempo.
                let nap = if l.seq == done { UNWATCHED } else { left.min(p.every) };
                if l.seq != done && left.is_zero() {
                    done = l.seq;
                    break l.frame.clone();
                }
                l = match slot.fresh.wait_timeout(l, nap) {
                    Ok((l, _)) => l,
                    Err(_) => return,
                };
            }
        };
        let Some(f) = frame else { continue };
        sent = Some(Instant::now());
        let (rgb, w, h) = lumen_frames::to_rgb(&Image { w: f.w, h: f.h, stride: f.stride, data: f.pixels() }, p.max_w, p.max_h);
        drop(f);
        tx.send_replace(Bytes::from(lumen_frames::encode_jpeg(&rgb, w, h)));
    }
}

/// O lado do telão.
pub struct Reader {
    camera: String,
    slot: Arc<Slot>,
    seen: u64,
}

/// A fonte `camera`, se ela tem imagem sem compressão.
pub fn open(camera: &str) -> Option<Reader> {
    let slot = SLOTS.lock().ok()?.get(camera)?.upgrade()?;
    Some(Reader { camera: camera.into(), slot, seen: 0 })
}

impl Reader {
    /// A fonte acabou, ou outra entrou no lugar (o celular reconectou).
    pub fn stale(&self) -> bool {
        self.slot.last.lock().is_ok_and(|l| l.closed)
            || SLOTS.lock().is_ok_and(|m| m.get(&self.camera).is_some_and(|s| !std::ptr::eq(s.as_ptr(), Arc::as_ptr(&self.slot))))
    }
}

impl lumen_render::FrameSource for Reader {
    fn poll(&mut self) -> Option<lumen_render::Frame> {
        let l = self.slot.last.lock().ok()?;
        if l.seq == self.seen {
            return None;
        }
        self.seen = l.seq;
        l.frame.clone().map(lumen_render::Frame::Raw)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lumen_render::FrameSource;

    fn frame(v: u8) -> Arc<Raw> {
        Arc::new(Raw { w: 16, h: 8, stride: 64, start: 0, data: vec![v; 64 * 8] })
    }

    #[test]
    fn the_telao_gets_the_newest_frame_and_the_preview_a_jpeg() {
        let (feed, mut rx) = Feed::new("pc-teste-raw", Preview::new(false));
        let mut r = open("pc-teste-raw").unwrap();
        assert!(r.poll().is_none());
        feed.push(frame(10));
        feed.push(frame(200));
        let Some(lumen_render::Frame::Raw(f)) = r.poll() else { panic!("sem quadro") };
        assert_eq!(f.pixels()[0], 200);
        assert!(r.poll().is_none(), "o mesmo quadro não volta");
        // Sem ninguém olhando, o último quadro ainda chega à prévia.
        let _watching = (rx.clone(), rx.clone());
        let until = Instant::now() + Duration::from_secs(5);
        loop {
            assert!(Instant::now() < until, "a prévia não recebeu o último quadro");
            if rx.has_changed().unwrap() {
                let jpg = rx.borrow_and_update().clone();
                let px = image::load_from_memory(&jpg).unwrap().to_rgb8().get_pixel(8, 4)[0];
                if px > 190 {
                    break;
                }
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        drop(feed);
        drop(r);
        let until = Instant::now() + Duration::from_secs(5);
        while open("pc-teste-raw").is_some() {
            assert!(Instant::now() < until, "a fonte desligada continua na lista");
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}
