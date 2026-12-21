//! Transmitir direto (prancha 08): o ffmpeg grava a tela do telão (ou da
//! transmissão) e o som da mesa (entrada de áudio) e manda por RTMP para o
//! YouTube, Facebook etc. Sem OBS.

use std::process::{Child, Command, Stdio};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, State};

use crate::{err, CmdResult};

#[derive(Serialize)]
pub struct AudioInput {
    id: String,
    name: String,
    default: bool,
}

fn ffmpeg() -> String {
    std::env::var("LUMEN_FFMPEG").unwrap_or_else(|_| "ffmpeg".into())
}

/// Entradas de áudio (o "som da mesa" costuma entrar pela entrada de linha
/// ou por uma interface USB).
#[tauri::command]
pub fn audio_inputs() -> Vec<AudioInput> {
    let (fmt, arg) = if cfg!(windows) { ("dshow", "-sources") } else { ("pulse", "-sources") };
    let Ok(out) = Command::new(ffmpeg()).args(["-hide_banner", arg, fmt]).output() else { return vec![] };
    let text = String::from_utf8_lossy(&out.stdout).to_string() + &String::from_utf8_lossy(&out.stderr);
    parse_sources(&text)
}

/// Linhas como `* alsa_input.pci… [Áudio interno] (none)`.
fn parse_sources(text: &str) -> Vec<AudioInput> {
    text.lines()
        .filter_map(|l| {
            let l = l.trim_end();
            if !l.starts_with("  ") && !l.starts_with("* ") {
                return None;
            }
            let default = l.starts_with('*');
            let rest = l[2..].trim();
            let (id, after) = rest.split_once(' ').unwrap_or((rest, ""));
            let name = after.split_once('[').and_then(|(_, n)| n.split_once(']')).map(|(n, _)| n.to_string()).unwrap_or(id.to_string());
            // Monitores são o som que sai do computador, não a mesa.
            (!id.ends_with(".monitor")).then(|| AudioInput { id: id.to_string(), name, default })
        })
        .collect()
}

#[derive(Deserialize)]
pub struct StreamConfig {
    /// Servidor RTMP, ex.: rtmp://a.rtmp.youtube.com/live2
    url: String,
    key: String,
    /// Monitor (índice) a transmitir.
    monitor: usize,
    /// Entrada de áudio (`None` = sem som).
    audio: Option<String>,
    /// kbit/s do vídeo.
    bitrate: u32,
}

#[derive(Default)]
pub struct Streaming(Mutex<Option<(Child, u64)>>);

#[derive(Serialize)]
pub struct StreamStatus {
    running: bool,
    since_ms: Option<u64>,
    /// Última mensagem de erro do ffmpeg, se parou sozinho.
    error: Option<String>,
}

fn now_ms() -> u64 {
    lumen_core::engine::now_ms()
}

#[tauri::command]
pub fn stream_start(app: AppHandle, st: State<Streaming>, cfg: StreamConfig) -> CmdResult<()> {
    let mut slot = st.0.lock().map_err(err)?;
    if slot.is_some() {
        return Err("já está transmitindo".into());
    }
    let url = cfg.url.trim().trim_end_matches('/');
    if !(url.starts_with("rtmp://") || url.starts_with("rtmps://")) || cfg.key.trim().is_empty() {
        return Err("informe o servidor (rtmp://…) e a chave da transmissão".into());
    }
    let m = app.available_monitors().map_err(err)?.into_iter().nth(cfg.monitor).ok_or("monitor não encontrado")?;
    let (x, y, w, h) = (m.position().x, m.position().y, m.size().width & !1, m.size().height & !1);
    let mut cmd = Command::new(ffmpeg());
    cmd.args(["-hide_banner", "-loglevel", "error", "-thread_queue_size", "512"]);
    if cfg!(windows) {
        cmd.args(["-f", "gdigrab", "-framerate", "30", "-offset_x", &x.to_string(), "-offset_y", &y.to_string()]);
        cmd.args(["-video_size", &format!("{w}x{h}"), "-i", "desktop"]);
    } else {
        let display = std::env::var("DISPLAY").unwrap_or_else(|_| ":0".into());
        cmd.args(["-f", "x11grab", "-framerate", "30", "-video_size", &format!("{w}x{h}")]);
        cmd.args(["-i", &format!("{display}+{x},{y}")]);
    }
    match &cfg.audio {
        Some(a) if cfg!(windows) => {
            cmd.args(["-thread_queue_size", "512", "-f", "dshow", "-i", &format!("audio={a}")]);
        }
        Some(a) => {
            cmd.args(["-thread_queue_size", "512", "-f", "pulse", "-i", a]);
        }
        // Sem som: o YouTube exige uma faixa de áudio, vai silêncio.
        None => {
            cmd.args(["-f", "lavfi", "-i", "anullsrc=r=48000:cl=stereo"]);
        }
    }
    let b = cfg.bitrate.clamp(500, 12000);
    cmd.args(["-vf", "scale=1920:1080:force_original_aspect_ratio=decrease,pad=1920:1080:(ow-iw)/2:(oh-ih)/2,format=yuv420p"]);
    cmd.args(["-c:v", "libx264", "-preset", "veryfast", "-tune", "zerolatency", "-g", "60"]);
    cmd.args(["-b:v", &format!("{b}k"), "-maxrate", &format!("{b}k"), "-bufsize", &format!("{}k", b * 2)]);
    cmd.args(["-c:a", "aac", "-b:a", "160k", "-ar", "48000", "-f", "flv"]);
    cmd.arg(format!("{url}/{}", cfg.key.trim()));
    cmd.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::piped());
    tracing::debug!(target: "lumen::transmissao", "{}", {
        // A chave da transmissão não vai para o registro.
        let args: Vec<String> = cmd.get_args().map(|a| a.to_string_lossy().into_owned()).collect();
        let shown: Vec<String> = args.iter().map(|a| if a.ends_with(cfg.key.trim()) { format!("{url}/(chave escondida)") } else { a.clone() }).collect();
        format!("transmitindo: {} {}", ffmpeg(), shown.join(" "))
    });
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    let child = cmd.spawn().map_err(|e| {
        if e.kind() == std::io::ErrorKind::NotFound {
            "o ffmpeg não está instalado neste computador".to_string()
        } else {
            e.to_string()
        }
    })?;
    *slot = Some((child, now_ms()));
    Ok(())
}

#[tauri::command]
pub fn stream_stop(st: State<Streaming>) -> CmdResult<()> {
    if let Some((mut c, _)) = st.0.lock().map_err(err)?.take() {
        let _ = c.kill();
        let _ = c.wait();
    }
    Ok(())
}

#[tauri::command]
pub fn stream_status(st: State<Streaming>) -> StreamStatus {
    let mut slot = match st.0.lock() {
        Ok(s) => s,
        Err(e) => return StreamStatus { running: false, since_ms: None, error: Some(e.to_string()) },
    };
    let Some((child, since)) = slot.as_mut() else { return StreamStatus { running: false, since_ms: None, error: None } };
    match child.try_wait() {
        Ok(None) => StreamStatus { running: true, since_ms: Some(*since), error: None },
        _ => {
            // Parou sozinho (rede caiu, chave errada…): conta o porquê.
            let mut msg = String::new();
            if let Some(mut e) = child.stderr.take() {
                use std::io::Read;
                let _ = e.read_to_string(&mut msg);
            }
            *slot = None;
            let last = msg.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("o ffmpeg parou").to_string();
            StreamStatus { running: false, since_ms: None, error: Some(last) }
        }
    }
}

/// O NDI precisa do NDI Runtime (gratuito, da Vizrt) instalado.
#[tauri::command]
pub fn ndi_runtime() -> bool {
    if let Some(dir) = ["NDI_RUNTIME_DIR_V6", "NDI_RUNTIME_DIR_V5"].iter().find_map(std::env::var_os) {
        return std::path::Path::new(&dir).exists();
    }
    ["/usr/lib", "/usr/local/lib", "/usr/lib/x86_64-linux-gnu", "/opt/ndi/lib"].iter().any(|d| {
        std::fs::read_dir(d)
            .map(|r| r.flatten().any(|e| e.file_name().to_string_lossy().starts_with("libndi.so")))
            .unwrap_or(false)
    })
}

/// Para a transmissão ao fechar o programa.
pub fn stop_all(app: &AppHandle) {
    if let Some(st) = app.try_state::<Streaming>() {
        let _ = stream_stop(st);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_pulse_sources_without_monitors() {
        let text = "Auto-detected sources for pulse:\n  x.monitor [Monitor of X] (none)\n* alsa_input.usb [Mesa USB] (none)\n  alsa_input.pci [Interno] (none)\n";
        let got = parse_sources(text);
        assert_eq!(got.len(), 2);
        assert_eq!((got[0].id.as_str(), got[0].name.as_str(), got[0].default), ("alsa_input.usb", "Mesa USB", true));
        assert!(!got[1].default);
    }
}
