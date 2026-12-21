//! Câmeras deste computador (webcam, placa de captura HDMI-USB). O ffmpeg lê
//! o aparelho e entrega quadros JPEG; eles entram no mesmo canal das câmeras
//! de celular, então qualquer tela (janela daqui ou pela rede) mostra igual.

use std::collections::HashMap;
use std::io::Read;
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;

use lumen_server::{watch, Bytes};
use serde::Serialize;
use tauri::{AppHandle, Manager};

use crate::{AppState, CmdResult};

#[derive(Debug, Clone, Serialize)]
pub struct LocalCamera {
    /// Aparelho (ex.: `/dev/video0`, nome no Windows, `test`).
    pub device: String,
    pub name: String,
    /// Id da câmera no estado ao vivo.
    pub id: String,
    pub on: bool,
}

struct Running {
    name: String,
    child: Child,
    frames: watch::Receiver<Bytes>,
}

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[derive(Default)]
pub struct Captures(Mutex<HashMap<String, Running>>);

fn camera_id(device: &str) -> String {
    let clean: String = device.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
    format!("pc-{}", clean.trim_matches('-'))
}

fn ffmpeg() -> String {
    std::env::var("LUMEN_FFMPEG").unwrap_or_else(|_| "ffmpeg".into())
}

/// Aparelhos de vídeo deste computador.
fn devices() -> Vec<(String, String)> {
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
            let name = std::fs::read_to_string(p.join("name")).unwrap_or_default();
            let name = name.trim().split(':').next().unwrap_or("Câmera").trim().to_string();
            out.push((format!("/dev/{}", e.file_name().to_string_lossy()), name));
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
                                out.push((name.to_string(), name.to_string()));
                            }
                        }
                    }
                } else if line.contains("(video)") {
                    // [dshow @ 0x..] "USB Video" (video)
                    if let Some(name) = line.split('"').nth(1) {
                        out.push((name.to_string(), name.to_string()));
                    }
                }
            }
        }
    }
    // Imagem de teste para conferir sem câmera (só no desenvolvimento).
    if cfg!(debug_assertions) {
        out.push(("test".into(), "Imagem de teste".into()));
    }
    out
}

fn input_args(device: &str, sized: bool) -> Vec<String> {
    let mut a: Vec<String> = vec![];
    let size = |a: &mut Vec<String>| {
        if sized {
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

/// Separa os JPEGs que o ffmpeg manda um atrás do outro.
pub fn split_jpegs(buf: &mut Vec<u8>, mut emit: impl FnMut(Bytes)) {
    loop {
        let Some(start) = buf.windows(2).position(|w| w == [0xFF, 0xD8]) else {
            buf.clear();
            return;
        };
        let Some(end) = buf[start + 2..].windows(2).position(|w| w == [0xFF, 0xD9]) else {
            buf.drain(..start);
            return;
        };
        let end = start + 2 + end + 2;
        emit(Bytes::copy_from_slice(&buf[start..end]));
        buf.drain(..end);
    }
}

fn spawn(device: &str, sized: bool) -> std::io::Result<Child> {
    let mut args: Vec<String> = ["-hide_banner", "-loglevel", "error"].map(String::from).to_vec();
    args.extend(input_args(device, sized));
    // Até 1280 de largura, 25 qps, JPEG (as telas desenham direto).
    args.extend(
        ["-an", "-vf", "scale='min(1280,iw)':-2,fps=25", "-c:v", "mjpeg", "-q:v", "5", "-f", "image2pipe", "-"]
            .map(String::from),
    );
    tracing::debug!(target: "lumen::camera", "abrindo “{device}”: {} {}", ffmpeg(), args.join(" "));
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
    // Primeiro em 1280×720; se o aparelho não aceitar, no formato dele.
    for sized in [true, false] {
        let mut child = spawn(device, sized).map_err(|e| {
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
                split_jpegs(&mut buf, |jpg| {
                    tx.send_replace(jpg);
                    if let Some(f) = first.take() {
                        let _ = f.send(());
                    }
                });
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
                tracing::debug!(target: "lumen::camera", "“{device}” mandou o primeiro quadro ({})", if sized { "1280×720" } else { "formato do aparelho" });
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
    let caps = app.state::<Captures>();
    let on = caps.0.lock().map(|m| m.keys().cloned().collect::<Vec<_>>()).unwrap_or_default();
    list.into_iter()
        .map(|(device, name)| LocalCamera { id: camera_id(&device), on: on.contains(&device), device, name })
        .collect()
}

#[tauri::command]
pub async fn set_local_camera(app: AppHandle, device: String, name: String, on: bool) -> CmdResult<()> {
    let caps = app.state::<Captures>();
    if !on {
        let removed = caps.0.lock().ok().and_then(|mut m| m.remove(&device));
        if removed.is_some() {
            if let Some(s) = app.state::<AppState>().server.lock().ok().as_ref().and_then(|s| s.as_ref()) {
                s.remove_camera(&camera_id(&device));
            }
        }
        return Ok(());
    }
    if caps.0.lock().map(|m| m.contains_key(&device)).unwrap_or(false) {
        return Ok(());
    }
    let dev = device.clone();
    let (child, frames) = tauri::async_runtime::spawn_blocking(move || start(&dev)).await.map_err(crate::err)??;
    let label = format!("{name} (computador)");
    if let Some(s) = app.state::<AppState>().server.lock().ok().as_ref().and_then(|s| s.as_ref()) {
        s.add_camera(&camera_id(&device), &label, frames.clone());
    }
    if let Ok(mut m) = caps.0.lock() {
        m.insert(device, Running { name: label, child, frames });
    }
    Ok(())
}

/// Desliga todas (ao fechar o programa).
pub fn stop_all(app: &AppHandle) {
    if let Ok(mut m) = app.state::<Captures>().0.lock() {
        m.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_concatenated_jpegs_across_reads() {
        let mut buf = vec![0x00, 0xFF, 0xD8, 1, 2, 0xFF, 0xD9, 0xFF, 0xD8, 3];
        let mut got = vec![];
        split_jpegs(&mut buf, |b| got.push(b.to_vec()));
        assert_eq!(got, vec![vec![0xFF, 0xD8, 1, 2, 0xFF, 0xD9]]);
        assert_eq!(buf, vec![0xFF, 0xD8, 3], "o pedaço do próximo fica para a próxima leitura");
        buf.extend([4, 0xFF, 0xD9]);
        split_jpegs(&mut buf, |b| got.push(b.to_vec()));
        assert_eq!(got[1], vec![0xFF, 0xD8, 3, 4, 0xFF, 0xD9]);
        assert!(buf.is_empty());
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
