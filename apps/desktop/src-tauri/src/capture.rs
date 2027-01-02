//! Câmeras deste computador (webcam, placa de captura HDMI-USB). O ffmpeg lê
//! o aparelho e entrega quadros JPEG; eles entram no mesmo canal das câmeras
//! de celular, então qualquer tela (janela daqui ou pela rede) mostra igual.
//! A captura de tela e de janela (`screencap.rs`) e o navegador embutido
//! (`browser.rs`) usam o mesmo registro.
//!
//! Como no OBS, as fontes ficam: o que estava ligado volta sozinho ao abrir o
//! Lumen (`restore`, lista `pc_sources` das configurações). Só sai da lista
//! quem o operador desliga; janela que fechou ou programa que saiu, não.
//!
//! Webcam sem o cabo (`watch_cameras`): sai do ar na hora, com aviso, e volta
//! sozinha quando é ligada de novo, com o mesmo id (as cenas não mudam). Ela é
//! reconhecida pelo aparelho (`Saved::hw`): ao religar, o Linux costuma dar
//! outro número (`/dev/video2` vira `/dev/video8`).

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::io::Read;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use lumen_server::{watch, Bytes};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use crate::notices::{self, Level};
use crate::{AppState, CmdResult};

#[derive(Debug, Clone, Serialize)]
pub struct LocalCamera {
    /// Chave da fonte: o caminho que o aparelho tinha quando foi ligado pela primeira vez
    /// (ex.: `/dev/video0`, nome no Windows, `test`). Continua a mesma se ele mudar de número.
    pub device: String,
    /// Onde o aparelho está agora.
    pub path: String,
    pub name: String,
    /// Id da câmera no estado ao vivo.
    pub id: String,
    pub on: bool,
}

/// Quem produz os quadros: o ffmpeg (câmeras) ou um fio do próprio Lumen
/// (tela e janela, em `screencap.rs`).
pub enum Worker {
    Ffmpeg(Child),
    Thread(Arc<AtomicBool>),
    /// Chamado uma vez ao desligar (navegador embutido: fecha a página).
    OnStop(Option<Box<dyn FnOnce() + Send>>),
}

struct Running {
    name: String,
    worker: Worker,
    frames: watch::Receiver<Bytes>,
}

impl Drop for Running {
    fn drop(&mut self) {
        match &mut self.worker {
            Worker::Ffmpeg(child) => {
                let _ = child.kill();
                let _ = child.wait();
            }
            Worker::Thread(stop) => stop.store(true, Ordering::Relaxed),
            Worker::OnStop(f) => {
                if let Some(f) = f.take() {
                    f();
                }
            }
        }
    }
}

#[derive(Default)]
pub struct Captures(Mutex<HashMap<String, Running>>);

/// Está ligada? (`device` é o aparelho da câmera ou a chave da tela/janela.)
pub fn is_on(app: &AppHandle, device: &str) -> bool {
    app.state::<Captures>().0.lock().map(|m| m.contains_key(device)).unwrap_or(false)
}

/// Põe a fonte no servidor (aparece como câmera em todas as telas).
pub fn add(app: &AppHandle, device: String, label: String, worker: Worker, frames: watch::Receiver<Bytes>) {
    if let Some(s) = app.state::<AppState>().server.lock().ok().as_ref().and_then(|s| s.as_ref()) {
        s.add_camera(&camera_id(&device), &label, frames.clone());
    }
    if let Ok(mut m) = app.state::<Captures>().0.lock() {
        m.insert(device, Running { name: label, worker, frames });
    }
}

/// Desliga e tira do servidor.
pub fn remove(app: &AppHandle, device: &str) {
    let removed = app.state::<Captures>().0.lock().ok().and_then(|mut m| m.remove(device));
    if removed.is_some() {
        if let Some(s) = app.state::<AppState>().server.lock().ok().as_ref().and_then(|s| s.as_ref()) {
            s.remove_camera(&camera_id(device));
        }
    }
}

pub fn camera_id(device: &str) -> String {
    let clean: String = device.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
    format!("pc-{}", clean.trim_matches('-'))
}

/// O ffmpeg de dentro do pacote (ou o do sistema): `lumen_core::tools`.
fn ffmpeg() -> std::ffi::OsString {
    lumen_core::tools::program("ffmpeg")
}

/// Aparelho de vídeo ligado neste computador agora.
#[derive(Debug, Clone, PartialEq)]
struct Found {
    /// Como abrir agora (muda quando o aparelho é religado).
    path: String,
    name: String,
    /// Quem ele é ([`Saved::hw`]).
    hw: String,
}

impl Found {
    fn named(path: &str, name: &str) -> Self {
        Self { path: path.into(), name: name.into(), hw: format!("nome:{name}") }
    }
}

/// Fabricante, modelo e número de série de uma webcam USB (`dir`: pasta dela no `/sys`).
#[cfg(target_os = "linux")]
fn usb_id(dir: &std::path::Path) -> Option<String> {
    // `device` é a parte de vídeo; o aparelho USB é a pasta de cima.
    let video = std::fs::canonicalize(dir.join("device")).ok()?;
    let read = |f: &str| std::fs::read_to_string(video.parent()?.join(f)).ok().map(|s| s.trim().to_string());
    Some(format!("usb:{}:{}:{}", read("idVendor")?, read("idProduct")?, read("serial").unwrap_or_default()))
}

/// Aparelhos de vídeo deste computador.
fn devices() -> Vec<Found> {
    let mut out = vec![];
    #[cfg(target_os = "linux")]
    if let Ok(dir) = std::fs::read_dir("/sys/class/video4linux") {
        let mut list: Vec<_> = dir.flatten().collect();
        list.sort_by_key(|e| e.file_name());
        for e in list {
            let p = e.path();
            // Cada webcam aparece duas vezes; a de índice 0 é a imagem.
            if std::fs::read_to_string(p.join("index")).map(|s| s.trim() != "0").unwrap_or(false) {
                continue;
            }
            let full = std::fs::read_to_string(p.join("name")).unwrap_or_default();
            let full = full.trim();
            let mut f = Found::named(&format!("/dev/{}", e.file_name().to_string_lossy()), full.split(':').next().unwrap_or("Câmera").trim());
            // O nome vai junto: há webcam com duas imagens (a comum e a infravermelha).
            f.hw = usb_id(&p).map_or_else(|| format!("nome:{full}"), |id| format!("{id}:{full}"));
            out.push(f);
        }
    }
    #[cfg(any(windows, target_os = "macos"))]
    {
        let (fmt, input) = if cfg!(windows) { ("dshow", "dummy") } else { ("avfoundation", "") };
        if let Ok(o) = Command::new(ffmpeg())
            .args(["-hide_banner", "-list_devices", "true", "-f", fmt, "-i", input])
            .stdin(Stdio::null())
            .output()
        {
            let text = String::from_utf8_lossy(&o.stderr);
            let mut video = !cfg!(target_os = "macos");
            for line in text.lines() {
                if cfg!(target_os = "macos") {
                    if line.contains("video devices") {
                        video = true;
                        continue;
                    }
                    if line.contains("audio devices") {
                        video = false;
                    }
                    // [AVFoundation indev @ 0x..] [0] FaceTime HD Camera
                    if video {
                        if let Some(name) = line.rsplit("] ").next().filter(|_| line.matches('[').count() >= 2) {
                            if !name.starts_with("Capture screen") {
                                out.push(Found::named(name, name));
                            }
                        }
                    }
                } else if line.contains("(video)") {
                    // [dshow @ 0x..] "USB Video" (video)
                    if let Some(name) = line.split('"').nth(1) {
                        out.push(Found::named(name, name));
                    }
                }
            }
        }
    }
    // Imagem de teste para conferir sem câmera (só no desenvolvimento).
    if cfg!(debug_assertions) {
        out.push(Found::named("test", "Imagem de teste"));
    }
    out
}

/// É câmera (tela, janela e página têm prefixo).
fn is_camera(device: &str) -> bool {
    !["tela:", "janela:", "web:"].iter().any(|p| device.starts_with(p))
}

/// A chave de cada aparelho ligado: a da fonte guardada que é ele, mesmo que tenha mudado de
/// número ou de porta; senão, o caminho de agora.
fn keys(found: &[Found], saved: &[Saved]) -> Vec<String> {
    // Da regra mais certa para a menos. `hw` vazio: guardada antes de o Lumen anotar o aparelho.
    let rules: [fn(&Found, &Saved) -> bool; 5] = [
        |f, s| s.hw == f.hw && s.device == f.path,
        |f, s| s.hw == f.hw,
        |f, s| s.hw.is_empty() && s.name == f.name && s.device == f.path,
        |f, s| s.hw.is_empty() && s.name == f.name,
        |f, s| s.hw.is_empty() && s.device == f.path,
    ];
    let mut out: Vec<Option<String>> = vec![None; found.len()];
    let mut left: Vec<&Saved> = saved.iter().filter(|s| is_camera(&s.device)).collect();
    for rule in rules {
        left.retain(|s| match (0..found.len()).find(|&i| out[i].is_none() && rule(&found[i], s)) {
            Some(i) => {
                out[i] = Some(s.device.clone());
                false
            }
            None => true,
        });
    }
    let taken = |k: &str| saved.iter().any(|s| s.device == k);
    found
        .iter()
        .zip(out)
        .map(|(f, k)| {
            // Aparelho novo com o número que era de outra fonte guardada: não toma o lugar dela.
            k.unwrap_or_else(|| {
                if !taken(&f.path) {
                    return f.path.clone();
                }
                (2..).map(|n| format!("{}#{n}", f.path)).find(|k| !taken(k)).expect("infinito")
            })
        })
        .collect()
}

/// Como abrir a câmera, do mais leve ao que sempre funciona (`start` tenta nessa ordem).
#[derive(Clone, Copy, Debug, PartialEq)]
enum Mode {
    /// Linux: pede MJPEG à webcam e repassa os quadros sem decodificar nem recodificar (o ffmpeg
    /// quase não usa o processador).
    Copy,
    /// 1280×720, recodificado em JPEG.
    Sized,
    /// No formato do aparelho, recodificado.
    Native,
}

impl Mode {
    fn label(self) -> &'static str {
        match self {
            Mode::Copy => "MJPEG da câmera, sem recodificar",
            Mode::Sized => "1280×720",
            Mode::Native => "formato do aparelho",
        }
    }
}

fn input_args(device: &str, mode: Mode) -> Vec<String> {
    let mut a: Vec<String> = vec![];
    let size = |a: &mut Vec<String>| {
        if mode == Mode::Copy {
            a.extend(["-input_format", "mjpeg"].map(String::from));
        }
        if mode != Mode::Native {
            a.extend(["-framerate", "30", "-video_size", "1280x720"].map(String::from));
        }
    };
    if device == "test" {
        a.extend(["-re", "-f", "lavfi", "-i", "testsrc2=size=1280x720:rate=25"].map(String::from));
    } else if cfg!(windows) {
        a.extend(["-f", "dshow"].map(String::from));
        size(&mut a);
        a.extend(["-i".into(), format!("video={device}")]);
    } else if cfg!(target_os = "macos") {
        a.extend(["-f", "avfoundation"].map(String::from));
        size(&mut a);
        a.extend(["-i".into(), device.into()]);
    } else {
        a.extend(["-f", "v4l2"].map(String::from));
        size(&mut a);
        a.extend(["-i".into(), device.into()]);
    }
    a
}

/// Tabela Huffman padrão do JPEG (Anexo K), como o ffmpeg grava com `-huffman default`.
const STD_DHT: [u8; 420] = [
    0xFF, 0xC4, 0x01, 0xA2, 0x00, 0x00, 0x01, 0x05, 0x01, 0x01, 0x01, 0x01, 0x01, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0A, 0x0B, 0x01, 0x00, 0x03, 0x01, 0x01, 0x01, 0x01,
    0x01, 0x01, 0x01, 0x01, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09,
    0x0A, 0x0B, 0x10, 0x00, 0x02, 0x01, 0x03, 0x03, 0x02, 0x04, 0x03, 0x05, 0x05, 0x04, 0x04, 0x00, 0x00, 0x01, 0x7D, 0x01,
    0x02, 0x03, 0x00, 0x04, 0x11, 0x05, 0x12, 0x21, 0x31, 0x41, 0x06, 0x13, 0x51, 0x61, 0x07, 0x22, 0x71, 0x14, 0x32, 0x81,
    0x91, 0xA1, 0x08, 0x23, 0x42, 0xB1, 0xC1, 0x15, 0x52, 0xD1, 0xF0, 0x24, 0x33, 0x62, 0x72, 0x82, 0x09, 0x0A, 0x16, 0x17,
    0x18, 0x19, 0x1A, 0x25, 0x26, 0x27, 0x28, 0x29, 0x2A, 0x34, 0x35, 0x36, 0x37, 0x38, 0x39, 0x3A, 0x43, 0x44, 0x45, 0x46,
    0x47, 0x48, 0x49, 0x4A, 0x53, 0x54, 0x55, 0x56, 0x57, 0x58, 0x59, 0x5A, 0x63, 0x64, 0x65, 0x66, 0x67, 0x68, 0x69, 0x6A,
    0x73, 0x74, 0x75, 0x76, 0x77, 0x78, 0x79, 0x7A, 0x83, 0x84, 0x85, 0x86, 0x87, 0x88, 0x89, 0x8A, 0x92, 0x93, 0x94, 0x95,
    0x96, 0x97, 0x98, 0x99, 0x9A, 0xA2, 0xA3, 0xA4, 0xA5, 0xA6, 0xA7, 0xA8, 0xA9, 0xAA, 0xB2, 0xB3, 0xB4, 0xB5, 0xB6, 0xB7,
    0xB8, 0xB9, 0xBA, 0xC2, 0xC3, 0xC4, 0xC5, 0xC6, 0xC7, 0xC8, 0xC9, 0xCA, 0xD2, 0xD3, 0xD4, 0xD5, 0xD6, 0xD7, 0xD8, 0xD9,
    0xDA, 0xE1, 0xE2, 0xE3, 0xE4, 0xE5, 0xE6, 0xE7, 0xE8, 0xE9, 0xEA, 0xF1, 0xF2, 0xF3, 0xF4, 0xF5, 0xF6, 0xF7, 0xF8, 0xF9,
    0xFA, 0x11, 0x00, 0x02, 0x01, 0x02, 0x04, 0x04, 0x03, 0x04, 0x07, 0x05, 0x04, 0x04, 0x00, 0x01, 0x02, 0x77, 0x00, 0x01,
    0x02, 0x03, 0x11, 0x04, 0x05, 0x21, 0x31, 0x06, 0x12, 0x41, 0x51, 0x07, 0x61, 0x71, 0x13, 0x22, 0x32, 0x81, 0x08, 0x14,
    0x42, 0x91, 0xA1, 0xB1, 0xC1, 0x09, 0x23, 0x33, 0x52, 0xF0, 0x15, 0x62, 0x72, 0xD1, 0x0A, 0x16, 0x24, 0x34, 0xE1, 0x25,
    0xF1, 0x17, 0x18, 0x19, 0x1A, 0x26, 0x27, 0x28, 0x29, 0x2A, 0x35, 0x36, 0x37, 0x38, 0x39, 0x3A, 0x43, 0x44, 0x45, 0x46,
    0x47, 0x48, 0x49, 0x4A, 0x53, 0x54, 0x55, 0x56, 0x57, 0x58, 0x59, 0x5A, 0x63, 0x64, 0x65, 0x66, 0x67, 0x68, 0x69, 0x6A,
    0x73, 0x74, 0x75, 0x76, 0x77, 0x78, 0x79, 0x7A, 0x82, 0x83, 0x84, 0x85, 0x86, 0x87, 0x88, 0x89, 0x8A, 0x92, 0x93, 0x94,
    0x95, 0x96, 0x97, 0x98, 0x99, 0x9A, 0xA2, 0xA3, 0xA4, 0xA5, 0xA6, 0xA7, 0xA8, 0xA9, 0xAA, 0xB2, 0xB3, 0xB4, 0xB5, 0xB6,
    0xB7, 0xB8, 0xB9, 0xBA, 0xC2, 0xC3, 0xC4, 0xC5, 0xC6, 0xC7, 0xC8, 0xC9, 0xCA, 0xD2, 0xD3, 0xD4, 0xD5, 0xD6, 0xD7, 0xD8,
    0xD9, 0xDA, 0xE2, 0xE3, 0xE4, 0xE5, 0xE6, 0xE7, 0xE8, 0xE9, 0xEA, 0xF2, 0xF3, 0xF4, 0xF5, 0xF6, 0xF7, 0xF8, 0xF9, 0xFA,
];

/// Muitas webcams mandam o MJPEG sem a tabela Huffman (usam a padrão sem escrever). O WebKit e o
/// renderizador nativo não abrem um JPEG assim: põe a tabela padrão antes dos dados.
pub fn with_dht(jpg: Bytes) -> Bytes {
    let b = &jpg[..];
    if b.len() < 4 || b[..2] != [0xFF, 0xD8] {
        return jpg;
    }
    let mut i = 2;
    while i + 4 <= b.len() {
        if b[i] != 0xFF {
            return jpg;
        }
        match b[i + 1] {
            0xFF => i += 1,
            0xC4 => return jpg,
            0xDA => {
                let mut out = Vec::with_capacity(b.len() + STD_DHT.len());
                out.extend_from_slice(&b[..i]);
                out.extend_from_slice(&STD_DHT);
                out.extend_from_slice(&b[i..]);
                return Bytes::from(out);
            }
            _ => i += 2 + usize::from(u16::from_be_bytes([b[i + 2], b[i + 3]])),
        }
    }
    jpg
}

fn spawn(device: &str, mode: Mode) -> std::io::Result<Child> {
    let mut args: Vec<String> = ["-hide_banner", "-loglevel", "error"].map(String::from).to_vec();
    args.extend(input_args(device, mode));
    let out: &[&str] = if mode == Mode::Copy {
        // Os JPEGs da própria câmera, como vieram.
        &["-an", "-c:v", "copy", "-f", "image2pipe", "-"]
    } else {
        // Até 1280 de largura, 25 qps, JPEG (as telas desenham direto).
        &["-an", "-vf", "scale='min(1280,iw)':-2,fps=25", "-c:v", "mjpeg", "-q:v", "5", "-f", "image2pipe", "-"]
    };
    args.extend(out.iter().map(|s| s.to_string()));
    tracing::debug!(target: "lumen::camera", "abrindo “{device}”: {} {}", ffmpeg().to_string_lossy(), args.join(" "));
    let mut cmd = Command::new(ffmpeg());
    cmd.args(&args).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // sem janela de console
    }
    cmd.spawn()
}

/// Liga a captura e espera o primeiro quadro (ou o erro do ffmpeg).
fn start(device: &str) -> Result<(Child, watch::Receiver<Bytes>), String> {
    let mut last_err = String::new();
    // Primeiro o MJPEG da câmera sem recodificar (Linux), depois 1280×720 e, se o aparelho não
    // aceitar, no formato dele.
    let modes: &[Mode] = if cfg!(target_os = "linux") && device != "test" { &[Mode::Copy, Mode::Sized, Mode::Native] } else { &[Mode::Sized, Mode::Native] };
    for &mode in modes {
        let mut child = spawn(device, mode).map_err(|e| {
            if e.kind() == std::io::ErrorKind::NotFound {
                "O ffmpeg não está instalado. No Linux: sudo apt install ffmpeg. No Windows, ele vem com o Lumen.".to_string()
            } else {
                format!("não consegui iniciar o ffmpeg: {e}")
            }
        })?;
        let (tx, rx) = watch::channel(Bytes::new());
        let mut out = child.stdout.take().expect("stdout");
        let mut err = child.stderr.take().expect("stderr");
        let (first_tx, first_rx) = std::sync::mpsc::channel::<()>();
        std::thread::spawn(move || {
            let mut buf = Vec::with_capacity(512 * 1024);
            let mut chunk = vec![0u8; 256 * 1024];
            let mut first = Some(first_tx);
            while let Ok(n) = out.read(&mut chunk) {
                if n == 0 {
                    break;
                }
                buf.extend_from_slice(&chunk[..n]);
                while let Some(jpg) = lumen_frames::next_jpeg(&mut buf) {
                    let jpg = Bytes::from(jpg);
                    tx.send_replace(if mode == Mode::Copy { with_dht(jpg) } else { jpg });
                    if let Some(f) = first.take() {
                        let _ = f.send(());
                    }
                }
                if buf.len() > 8 * 1024 * 1024 {
                    buf.clear();
                }
            }
            // Acabou: `tx` cai e quem assiste fica sabendo.
        });
        let errs = std::sync::Arc::new(Mutex::new(String::new()));
        let e2 = errs.clone();
        let dev = device.to_string();
        std::thread::spawn(move || {
            let mut s = String::new();
            let _ = err.read_to_string(&mut s);
            tracing::debug!(target: "lumen::camera", "ffmpeg de “{dev}” terminou{}", if s.trim().is_empty() { String::new() } else { format!(": {}", s.trim()) });
            if let Ok(mut e) = e2.lock() {
                *e = s;
            }
        });
        match first_rx.recv_timeout(std::time::Duration::from_secs(8)) {
            Ok(()) => {
                tracing::debug!(target: "lumen::camera", "“{device}” mandou o primeiro quadro ({})", mode.label());
                return Ok((child, rx));
            }
            Err(_) => {
                let _ = child.kill();
                let _ = child.wait();
                std::thread::sleep(std::time::Duration::from_millis(100));
                last_err = errs.lock().map(|e| e.trim().to_string()).unwrap_or_default();
                if device == "test" {
                    break;
                }
            }
        }
    }
    let busy = last_err.contains("busy") || last_err.contains("Device or resource");
    Err(if busy {
        "A câmera está em uso por outro programa (feche o OBS, Zoom ou navegador que a esteja usando).".into()
    } else if last_err.is_empty() {
        "A câmera não mandou imagem.".into()
    } else {
        format!("A câmera não abriu: {}", last_err.lines().last().unwrap_or_default())
    })
}

const SAVED_KEY: &str = "pc_sources";
/// Ler e gravar a lista ao mesmo tempo perderia fontes.
static SAVED_LOCK: Mutex<()> = Mutex::new(());

/// Uma fonte deste computador que fica ligada (volta ao abrir o Lumen).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct Saved {
    /// O mesmo `device` do registro: aparelho da câmera, `tela:<n>`,
    /// `janela:<nome>` ou `web:<id>`.
    pub device: String,
    pub name: String,
    /// Janela: o programa (classe no Linux, .exe no Windows) e o título, para
    /// achar a janela de novo.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub app: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub title: String,
    /// Webcam: qual aparelho é (USB: fabricante, modelo e série; senão, o nome).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub hw: String,
}

pub fn saved(app: &AppHandle) -> Vec<Saved> {
    let st = app.state::<AppState>();
    let raw = st.engine.db().setting(SAVED_KEY).ok().flatten();
    raw.and_then(|j| serde_json::from_str(&j).ok()).unwrap_or_default()
}

/// As janelas e telas guardadas, para o som delas (`sound.rs`).
pub fn captured(app: &AppHandle) -> Vec<lumen_core::mixer::Captured> {
    let is = |d: &str| d.starts_with("janela:") || d.starts_with("tela:");
    saved(app).into_iter().filter(|s| is(&s.device)).map(|s| lumen_core::mixer::Captured { id: camera_id(&s.device), app: s.app }).collect()
}

fn edit_saved(app: &AppHandle, f: impl FnOnce(&mut Vec<Saved>)) {
    let _g = SAVED_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut list = saved(app);
    let before = list.clone();
    f(&mut list);
    if list == before {
        return;
    }
    let st = app.state::<AppState>();
    let r = serde_json::to_string(&list).map_err(crate::err).and_then(|j| st.engine.db().set_setting(SAVED_KEY, &j).map_err(crate::err));
    if let Err(e) = r {
        tracing::warn!("não consegui guardar as fontes ligadas: {e}");
    }
}

/// Guarda a fonte ligada (troca a que tiver o mesmo `device`).
pub fn remember(app: &AppHandle, s: Saved) {
    edit_saved(app, |list| match list.iter_mut().find(|x| x.device == s.device) {
        Some(x) => *x = s,
        None => list.push(s),
    });
}

/// O operador desligou: não volta mais sozinha.
pub fn forget(app: &AppHandle, device: &str) {
    edit_saved(app, |list| list.retain(|x| x.device != device));
}

/// Religa as fontes que estavam ligadas quando o Lumen fechou. Câmeras e
/// páginas aqui; tela e janela, em `screencap::watch_saved` (que também traz de
/// volta a janela que fechou e abriu de novo).
pub fn restore(app: &AppHandle) {
    let list = saved(app);
    if !list.is_empty() {
        tracing::debug!(target: "lumen::camera", "religando {} fonte(s) deste computador", list.len());
    }
    let pages: Vec<Saved> = list.into_iter().filter(|s| s.device.starts_with("web:")).collect();
    watch_cameras(app);
    let a = app.clone();
    tauri::async_runtime::spawn(async move {
        // Uma de cada vez (o navegador embutido abre uma vez só).
        for s in pages {
            let id = s.device.trim_start_matches("web:").to_string();
            if let Err(e) = crate::browser::browser_set_on(a.clone(), id, true).await {
                tracing::debug!(target: "lumen::navegador", "não religou a página “{}”: {e}", s.name);
            }
        }
    });
    crate::screencap::watch_saved(app);
}

// ---------- Webcam que sai e volta ----------

/// Sem quadro novo por este tempo, a câmera travou (com o cabo ligado): reabre.
const FROZEN: Duration = Duration::from_secs(5);
/// Procurar no Linux é ler uma pasta; no Windows e no Mac abre o ffmpeg.
const SCAN: Duration = Duration::from_secs(if cfg!(target_os = "linux") { 2 } else { 5 });
/// Câmera que está ligada mas não abriu (em uso por outro programa).
const RETRY: Duration = Duration::from_secs(5);
/// Cabo com mau contato: um aviso por câmera neste intervalo.
const QUIET: Duration = Duration::from_secs(30);

/// Travadas de uma webcam nos últimos minutos. Com defeito (cabo, porta USB, a própria câmera), ela
/// trava sem parar, e reabrir toda hora pesa no computador e pisca no telão: espera cada vez mais.
#[derive(Default)]
struct Freezes(Vec<Instant>);

impl Freezes {
    const WINDOW: Duration = Duration::from_secs(600);
    /// A partir daqui é defeito, não um tropeço.
    const FAULTY: usize = 3;

    /// Travou agora: quanto esperar para reabrir.
    fn froze(&mut self, now: Instant) -> Duration {
        self.0.retain(|t| now.duration_since(*t) < Self::WINDOW);
        self.0.push(now);
        match self.0.len().checked_sub(Self::FAULTY) {
            None => Duration::ZERO,
            Some(extra) => Duration::from_secs((15 << extra.min(2)).min(60)),
        }
    }

    fn count(&self) -> usize {
        self.0.len()
    }

    /// Nenhuma travada há um bom tempo.
    fn calm(&self, now: Instant) -> bool {
        self.0.iter().all(|t| now.duration_since(*t) >= Self::WINDOW)
    }

    fn faulty(&self) -> bool {
        self.count() >= Self::FAULTY
    }
}

/// Por que cada fonte guardada não está no ar (mostrado em Cenas › Fontes).
static TROUBLE: Mutex<BTreeMap<String, String>> = Mutex::new(BTreeMap::new());
/// O programa está fechando: não religa mais nada.
static CLOSING: AtomicBool = AtomicBool::new(false);

fn set_trouble(device: &str, why: Option<&str>) {
    let mut t = TROUBLE.lock().unwrap_or_else(|e| e.into_inner());
    match why {
        Some(w) => t.insert(device.into(), w.into()),
        None => t.remove(device),
    };
}

/// Câmeras abrindo agora: o operador e a vigia não abrem a mesma ao mesmo tempo.
static OPENING: (Mutex<BTreeSet<String>>, Condvar) = (Mutex::new(BTreeSet::new()), Condvar::new());
struct Opening(String);

impl Opening {
    fn wait(device: &str) -> Self {
        let mut busy = OPENING.0.lock().unwrap_or_else(|e| e.into_inner());
        while busy.contains(device) {
            busy = OPENING.1.wait(busy).unwrap_or_else(|e| e.into_inner());
        }
        busy.insert(device.into());
        Self(device.into())
    }
}

impl Drop for Opening {
    fn drop(&mut self) {
        OPENING.0.lock().unwrap_or_else(|e| e.into_inner()).remove(&self.0);
        OPENING.1.notify_all();
    }
}

/// Abre a câmera `device` no aparelho `f` e põe no servidor. `back`: é a vigia religando (se o
/// operador a desligou enquanto abria, desiste). Espera o primeiro quadro: não chame na interface.
fn open(app: &AppHandle, device: &str, name: &str, f: &Found, back: bool) -> Result<bool, String> {
    let _busy = Opening::wait(device);
    if is_on(app, device) {
        return Ok(true);
    }
    let (child, frames) = start(&f.path)?;
    let label = format!("{name} (computador)");
    let quit = CLOSING.load(Ordering::Relaxed);
    if quit || (back && !saved(app).iter().any(|s| s.device == device)) {
        drop(Running { name: label, worker: Worker::Ffmpeg(child), frames });
        return Ok(false);
    }
    remember(app, Saved { device: device.into(), name: name.into(), hw: f.hw.clone(), ..Saved::default() });
    add(app, device.into(), label, Worker::Ffmpeg(child), frames);
    set_trouble(device, None);
    Ok(true)
}

/// Situação de uma câmera ligada, pelos quadros que chegam.
#[derive(Debug, PartialEq)]
enum Pulse {
    Ok,
    /// O leitor terminou: cabo solto ou aparelho desligado.
    Gone,
    Frozen,
}

struct Watch {
    frames: watch::Receiver<Bytes>,
    last: Instant,
}

impl Watch {
    fn check(&mut self, now: Instant, frozen: Duration) -> Pulse {
        match self.frames.has_changed() {
            Err(_) => Pulse::Gone,
            Ok(true) => {
                self.frames.mark_unchanged();
                self.last = now;
                Pulse::Ok
            }
            Ok(false) if now.duration_since(self.last) > frozen => Pulse::Frozen,
            Ok(false) => Pulse::Ok,
        }
    }
}

/// Vigia as webcams: tira do ar a que parou e religa as guardadas que voltaram (também ao abrir o
/// Lumen com ela ainda fora da tomada).
fn watch_cameras(app: &AppHandle) {
    let app = app.clone();
    let spawned = std::thread::Builder::new().name("webcams".into()).spawn(move || {
        let mut on: HashMap<String, Watch> = HashMap::new();
        let mut told: HashMap<String, Instant> = HashMap::new();
        let mut retry: HashMap<String, Instant> = HashMap::new();
        let mut freezes: HashMap<String, Freezes> = HashMap::new();
        let mut scan = Instant::now();
        while !CLOSING.load(Ordering::Relaxed) {
            let now = Instant::now();
            // Quem parou de mandar imagem.
            let running: Vec<(String, watch::Receiver<Bytes>)> = match app.state::<Captures>().0.lock() {
                Ok(m) => m.iter().filter(|(_, r)| matches!(r.worker, Worker::Ffmpeg(_))).map(|(d, r)| (d.clone(), r.frames.clone())).collect(),
                Err(_) => vec![],
            };
            on.retain(|d, w| running.iter().any(|(x, rx)| x == d && w.frames.same_channel(rx)));
            for (device, frames) in running {
                let w = on.entry(device.clone()).or_insert_with(|| Watch { frames, last: now });
                let why = match w.check(now, FROZEN) {
                    Pulse::Ok => continue,
                    Pulse::Gone => "desconectada",
                    Pulse::Frozen => "a imagem travou; reabrindo",
                };
                on.remove(&device);
                let mut wait = Duration::ZERO;
                let mut times = 0;
                if why != "desconectada" {
                    let f = freezes.entry(device.clone()).or_default();
                    wait = f.froze(now);
                    times = f.count();
                }
                if wait.is_zero() {
                    set_trouble(&device, Some(why));
                } else {
                    set_trouble(&device, Some(&format!("travando muito; tenta de novo em {} s", wait.as_secs())));
                    retry.insert(device.clone(), now + wait);
                }
                remove(&app, &device);
                scan = now;
                let name = saved(&app).into_iter().find(|s| s.device == device).map_or_else(|| "Câmera".into(), |s| s.name);
                tracing::debug!(target: "lumen::camera", "“{name}” ({device}) saiu: {why} (travadas: {times}, espera: {} s)", wait.as_secs());
                if times >= Freezes::FAULTY {
                    crate::suggest::webcam(&app, &device, &name, true);
                    // Um aviso só, que diz o que fazer; depois a fonte mostra a situação em Cenas.
                    if times == Freezes::FAULTY {
                        notices::add(&app, Level::Error, "camera", &format!("“{name}” está travando muito"),
                            "Troque o cabo ou a porta USB, ou use outra câmera. O Lumen vai esperar mais antes de abrir de novo.", true);
                    }
                    told.insert(device, now);
                    continue;
                }
                if told.get(&device).is_none_or(|t| now.duration_since(*t) > QUIET) {
                    told.insert(device, now);
                    if why == "desconectada" {
                        notices::add(&app, Level::Warn, "camera", &format!("“{name}” desconectou"), "Confira o cabo. Ela volta sozinha quando for ligada de novo.", true);
                    } else {
                        notices::add(&app, Level::Warn, "camera", &format!("“{name}” parou de mandar imagem"), "O Lumen está abrindo a câmera de novo.", true);
                    }
                }
            }
            // Quem ficou dez minutos sem travar de novo sai das sugestões.
            freezes.retain(|device, f| {
                let calm = f.calm(now);
                if calm {
                    crate::suggest::webcam(&app, device, "", false);
                }
                !calm
            });
            // Quem voltou.
            if now >= scan {
                scan = now + SCAN;
                let list = saved(&app);
                let out: Vec<&Saved> = list.iter().filter(|s| is_camera(&s.device) && !is_on(&app, &s.device)).collect();
                if !out.is_empty() {
                    let found = devices();
                    let keys = keys(&found, &list);
                    for s in out {
                        let Some(i) = keys.iter().position(|k| *k == s.device) else {
                            // Tirada do computador: ao voltar (outro cabo, outra porta), começa do zero.
                            retry.remove(&s.device);
                            freezes.remove(&s.device);
                            crate::suggest::webcam(&app, &s.device, &s.name, false);
                            set_trouble(&s.device, Some("desconectada"));
                            continue;
                        };
                        if retry.get(&s.device).is_some_and(|t| now < *t) {
                            continue;
                        }
                        match open(&app, &s.device, &s.name, &found[i], true) {
                            Ok(true) => {
                                retry.remove(&s.device);
                                tracing::debug!(target: "lumen::camera", "“{}” religou em {}", s.name, found[i].path);
                                if told.contains_key(&s.device) && !freezes.get(&s.device).is_some_and(Freezes::faulty) {
                                    notices::add(&app, Level::Ok, "camera", &format!("“{}” voltou", s.name), "", true);
                                }
                            }
                            Ok(false) => {}
                            Err(e) => {
                                if TROUBLE.lock().is_ok_and(|t| t.get(&s.device) != Some(&e)) {
                                    tracing::debug!(target: "lumen::camera", "não religou a câmera “{}”: {e}", s.name);
                                }
                                set_trouble(&s.device, Some(&e));
                                retry.insert(s.device.clone(), Instant::now() + RETRY);
                            }
                        }
                    }
                }
            }
            std::thread::sleep(Duration::from_millis(500));
        }
    });
    if let Err(e) = spawned {
        tracing::warn!("vigia das webcams: {e}");
    }
}

/// Fonte guardada que não está no ar agora (janela de um programa fechado,
/// câmera desconectada, página que não abriu).
#[derive(Debug, Clone, Serialize)]
pub struct Waiting {
    pub device: String,
    pub name: String,
    /// Id da câmera quando voltar.
    pub camera: String,
    /// Webcam: por que não está no ar ("desconectada", em uso por outro programa).
    pub note: Option<String>,
}

#[tauri::command]
pub fn waiting_sources(app: AppHandle) -> Vec<Waiting> {
    let trouble = TROUBLE.lock().map(|t| t.clone()).unwrap_or_default();
    saved(&app)
        .into_iter()
        .filter(|s| !is_on(&app, &s.device))
        .map(|s| Waiting { camera: camera_id(&s.device), note: trouble.get(&s.device).cloned(), device: s.device, name: s.name })
        .collect()
}

/// Esquece a fonte (desliga, se estiver ligada, e não volta mais sozinha).
#[tauri::command]
pub fn forget_source(app: AppHandle, device: String) {
    forget(&app, &device);
    remove(&app, &device);
}

/// Recoloca as câmeras ligadas no servidor (depois que ele reinicia).
pub fn register_all(app: &AppHandle) {
    let st = app.state::<AppState>();
    let caps = app.state::<Captures>();
    let (Ok(server), Ok(map)) = (st.server.lock(), caps.0.lock()) else { return };
    if let Some(s) = server.as_ref() {
        for (device, r) in map.iter() {
            s.add_camera(&camera_id(device), &r.name, r.frames.clone());
        }
    }
}

#[tauri::command]
pub async fn local_cameras(app: AppHandle) -> Vec<LocalCamera> {
    let list = tauri::async_runtime::spawn_blocking(devices).await.unwrap_or_default();
    let keys = keys(&list, &saved(&app));
    let caps = app.state::<Captures>();
    let on = caps.0.lock().map(|m| m.keys().cloned().collect::<Vec<_>>()).unwrap_or_default();
    list.into_iter()
        .zip(keys)
        .map(|(f, device)| LocalCamera { id: camera_id(&device), on: on.contains(&device), device, path: f.path, name: f.name })
        .collect()
}

#[tauri::command]
pub async fn set_local_camera(app: AppHandle, device: String, name: String, on: bool) -> CmdResult<()> {
    if !on {
        forget(&app, &device);
        remove(&app, &device);
        return Ok(());
    }
    tauri::async_runtime::spawn_blocking(move || {
        let found = devices();
        let i = keys(&found, &saved(&app)).iter().position(|k| *k == device).ok_or("A câmera não está conectada.")?;
        open(&app, &device, &name, &found[i], false).map(|_| ())
    })
    .await
    .map_err(crate::err)?
}

/// Desliga todas (ao fechar o programa).
pub fn stop_all(app: &AppHandle) {
    CLOSING.store(true, Ordering::Relaxed);
    // Solta a trava antes de desligar: quem desliga pode precisar dela.
    let all = app.state::<Captures>().0.lock().map(|mut m| std::mem::take(&mut *m)).unwrap_or_default();
    drop(all);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_webcam_that_keeps_freezing_waits_longer() {
        let t = Instant::now();
        let mut f = Freezes::default();
        let waits: Vec<u64> = (0..6).map(|i| f.froze(t + Duration::from_secs(i * 60)).as_secs()).collect();
        assert_eq!(waits, [0, 0, 15, 30, 60, 60]);
        assert!(f.faulty());
        // Dez minutos sem travar: foi um tropeço, reabre na hora.
        assert_eq!(f.froze(t + Duration::from_secs(1000)).as_secs(), 0);
        assert!(!f.faulty());
    }

    #[test]
    fn mjpeg_without_huffman_table_gets_the_standard_one() {
        // JPEG com as tabelas padrão; tira a(s) tabela(s) Huffman, como certas webcams mandam.
        let img = image::RgbImage::from_fn(32, 16, |x, y| image::Rgb([(x * 8) as u8, (y * 16) as u8, 90]));
        let mut full = Vec::new();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut full, 80).encode_image(&img).unwrap();
        let mut bare = full[..2].to_vec();
        let mut i = 2;
        while full[i + 1] != 0xDA {
            let len = 2 + usize::from(u16::from_be_bytes([full[i + 2], full[i + 3]]));
            if full[i + 1] != 0xC4 {
                bare.extend_from_slice(&full[i..i + len]);
            }
            i += len;
        }
        bare.extend_from_slice(&full[i..]);
        assert!(!bare.windows(2).any(|w| w == [0xFF, 0xC4]) || bare.len() < full.len());

        let fixed = with_dht(Bytes::from(bare));
        let back = image::load_from_memory(&fixed).expect("abre com a tabela padrão").to_rgb8();
        let want = image::load_from_memory(&full).unwrap().to_rgb8();
        assert_eq!(back, want);
        // Já tem a tabela: fica como veio.
        let same = Bytes::from(full.clone());
        assert_eq!(with_dht(same.clone()), same);
    }

    #[test]
    fn saved_sources_round_trip() {
        let s = Saved { device: "janela:google-chrome".into(), name: "Janela: Live".into(), app: "Google-chrome".into(), title: "Live - YouTube".into(), ..Saved::default() };
        let back: Vec<Saved> = serde_json::from_str(&serde_json::to_string(&vec![s.clone()]).unwrap()).unwrap();
        assert_eq!(back, vec![s]);
        let cam: Saved = serde_json::from_str(r#"{"device":"/dev/video0","name":"Webcam"}"#).unwrap();
        assert!(cam.app.is_empty() && !serde_json::to_string(&cam).unwrap().contains("app"));
    }

    fn cam(path: &str, name: &str, hw: &str) -> Found {
        Found { path: path.into(), name: name.into(), hw: hw.into() }
    }
    fn kept(device: &str, name: &str, hw: &str) -> Saved {
        Saved { device: device.into(), name: name.into(), hw: hw.into(), ..Saved::default() }
    }

    /// Caso real: a webcam saiu da USB como `/dev/video2` e voltou como `/dev/video8`.
    #[test]
    fn webcam_keeps_its_key_when_the_number_changes() {
        let list = [kept("/dev/video0", "Do notebook", "usb:a"), kept("/dev/video2", "Do púlpito", "usb:b"), kept("tela:1", "Tela", "")];
        let found = [cam("/dev/video0", "HD", "usb:a"), cam("/dev/video8", "GENERAL", "usb:b")];
        assert_eq!(keys(&found, &list), ["/dev/video0", "/dev/video2"]);
        // Ao ligar o computador os números podem trocar entre si.
        let found = [cam("/dev/video0", "GENERAL", "usb:b"), cam("/dev/video2", "HD", "usb:a")];
        assert_eq!(keys(&found, &list), ["/dev/video2", "/dev/video0"]);
        // Outra câmera com o número da que saiu não entra no lugar dela.
        let found = [cam("/dev/video2", "Nova", "usb:c"), cam("/dev/video4", "Outra", "usb:d")];
        assert_eq!(keys(&found, &list), ["/dev/video2#2", "/dev/video4"]);
        assert_eq!(camera_id("/dev/video2#2"), "pc-dev-video2-2");
    }

    #[test]
    fn two_equal_webcams_and_old_lists() {
        let list = [kept("/dev/video0", "A", "usb:x"), kept("/dev/video2", "B", "usb:x")];
        let found = [cam("/dev/video2", "Cam", "usb:x"), cam("/dev/video6", "Cam", "usb:x")];
        assert_eq!(keys(&found, &list), ["/dev/video2", "/dev/video0"], "a que não mudou fica com a chave dela");
        // Guardadas por uma versão antiga, sem o aparelho anotado: nome, depois caminho.
        let old = [kept("/dev/video0", "HD WebCam", ""), kept("/dev/video2", "GENERAL WEBCAM", "")];
        let found = [cam("/dev/video0", "HD WebCam", "usb:a"), cam("/dev/video8", "GENERAL WEBCAM", "usb:b")];
        assert_eq!(keys(&found, &old), ["/dev/video0", "/dev/video2"]);
        let renamed = [kept("/dev/video0", "Do notebook", "")];
        assert_eq!(keys(&found[..1], &renamed), ["/dev/video0"]);
    }

    #[test]
    fn camera_without_frames_is_noticed() {
        let (tx, rx) = watch::channel(Bytes::new());
        let t = Instant::now();
        let mut w = Watch { frames: rx, last: t };
        let s = Duration::from_secs;
        tx.send_replace(Bytes::from_static(b"1"));
        assert_eq!(w.check(t + s(4), s(5)), Pulse::Ok);
        assert_eq!(w.check(t + s(8), s(5)), Pulse::Ok, "4 s sem quadro ainda não é travada");
        assert_eq!(w.check(t + s(10), s(5)), Pulse::Frozen);
        tx.send_replace(Bytes::from_static(b"2"));
        assert_eq!(w.check(t + s(11), s(5)), Pulse::Ok);
        drop(tx);
        assert_eq!(w.check(t + s(12), s(5)), Pulse::Gone, "o cabo saiu");
    }

    #[test]
    fn camera_ids_are_safe() {
        assert_eq!(camera_id("/dev/video0"), "pc-dev-video0");
        assert_eq!(camera_id("USB Video"), "pc-USB-Video");
    }

    #[test]
    #[ignore = "precisa do ffmpeg"]
    fn test_pattern_produces_frames() {
        let (_child, mut rx) = start("test").unwrap();
        assert!(rx.borrow_and_update().starts_with(&[0xFF, 0xD8]));
    }
}
