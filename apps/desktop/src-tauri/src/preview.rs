//! Visualizar (tela Mídia): toca um vídeo ou uma música só na janela do operador, para conferir
//! antes de projetar. Nada vai para o telão, e o som sai só pela saída do técnico.
//!
//! Regra de ouro: na dúvida, mudo. Sem saída do técnico escolhida, com ela desligada do computador
//! ou igual à da igreja, a prévia toca sem som (o sistema mandaria o som para a saída padrão, que
//! costuma ser a caixa da igreja).
//!
//! É um player da libmpv, não a WebView: ela não abre os vídeos de celular em HEVC e só toca na
//! saída padrão. A janela busca os quadros (`preview_frame`); se para de buscar (fechou,
//! recarregou), a prévia termina sozinha.

use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use lumen_core::settings::GeneralSettings;
use lumen_core::MediaKind;
use lumen_render::mpv::{Api, Player, PlayerOptions};
use lumen_render::sound::meter;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager};

use crate::{err, AppState, CmdResult};

const MAX_W: u32 = 960;
const MAX_H: u32 = 540;
/// 15 quadros por segundo bastam para conferir, e a janela continua leve.
const EVERY: Duration = Duration::from_millis(66);
/// A janela parou de buscar os quadros: termina.
const ABANDONED: Duration = Duration::from_secs(6);

/// Por que a prévia está com ou sem som.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Ear {
    Ok,
    /// Nenhuma saída do técnico escolhida.
    Unset,
    /// A escolhida não está ligada no computador.
    Missing,
    /// É a mesma da igreja.
    Church,
}

/// `default`: a saída padrão do sistema, quando se sabe (a da igreja, se ela não tem uma escolhida).
fn ear(tech: Option<&str>, church: Option<&str>, default: Option<&str>, found: &[String]) -> Ear {
    let Some(t) = tech else { return Ear::Unset };
    if !found.iter().any(|d| d == t) {
        return Ear::Missing;
    }
    // "pipewire/alsa_output.x" e "pulse/alsa_output.x" são o mesmo aparelho.
    let sink = |d: &str| d.split_once('/').map_or(d, |(_, s)| s).to_string();
    match church.or(default) {
        Some(c) if sink(c) == sink(t) => Ear::Church,
        _ => Ear::Ok,
    }
}

/// Nome da saída padrão do sistema (no Linux, com PipeWire).
#[cfg(windows)]
pub(crate) fn default_sink() -> Option<String> {
    lumen_render::wasapi::default_device()
}

#[cfg(not(windows))]
pub(crate) fn default_sink() -> Option<String> {
    if !cfg!(target_os = "linux") {
        return None;
    }
    let out = std::process::Command::new("wpctl").args(["inspect", "@DEFAULT_AUDIO_SINK@"]).output().ok()?;
    sink_name(&String::from_utf8_lossy(&out.stdout))
}

#[cfg(any(not(windows), test))]
fn sink_name(inspect: &str) -> Option<String> {
    let line = inspect.lines().find(|l| l.contains("node.name ="))?;
    Some(line.split('"').nth(1)?.to_string())
}

enum Msg {
    Play,
    Pause,
    Seek(u64),
    Volume(u8),
    General(Box<GeneralSettings>),
}

#[derive(Default)]
struct Shared {
    jpeg: Vec<u8>,
    /// Última vez que a janela buscou.
    asked: Option<Instant>,
}

struct Open {
    tx: Sender<Msg>,
    shared: Arc<Mutex<Shared>>,
}

#[derive(Default)]
pub struct Preview(Mutex<Option<Open>>);

impl Preview {
    fn send(&self, m: Msg) {
        if let Ok(o) = self.0.lock() {
            if let Some(o) = o.as_ref() {
                let _ = o.tx.send(m);
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
struct State {
    id: i64,
    playing: bool,
    position_ms: u64,
    ended: bool,
    ear: Ear,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Control {
    Play,
    Pause,
    Seek { ms: u64 },
    Volume { volume: u8 },
}

/// Começa a tocar na janela (fecha a prévia anterior).
#[tauri::command]
pub fn preview_open(app: AppHandle, id: i64, volume: u8) -> CmdResult<()> {
    let api = lumen_render::mpv::api().ok_or("Para visualizar com som é preciso a libmpv (vem junto do programa instalado).")?;
    let st = app.state::<AppState>();
    let db = st.engine.db();
    let m = db.get_media(id).map_err(err)?;
    let general = crate::sound::direct(crate::load_general(&db));
    let perf = lumen_core::perf::PerfSettings::load(&db).ok().flatten().unwrap_or_default();
    drop(db);
    let path = crate::media::media_dir(&app)?.join(&m.file).to_string_lossy().into_owned();
    let (tx, rx) = mpsc::channel();
    let shared = Arc::new(Mutex::new(Shared { jpeg: vec![], asked: Some(Instant::now()) }));
    let job = Job {
        app: app.clone(),
        id,
        path,
        video: m.kind == MediaKind::Video,
        hwdec: perf.hw_decode,
        volume,
        gain: gain(&general),
        tech: general.tech_device,
        church: general.audio_device,
    };
    let s = shared.clone();
    std::thread::Builder::new()
        .name("visualizar".into())
        .spawn(move || {
            if let Err(e) = job.run(api, &rx, &s) {
                tracing::warn!("visualizar: {e}");
            }
        })
        .map_err(err)?;
    // A prévia anterior termina quando o `tx` dela cai.
    *app.state::<Preview>().0.lock().map_err(err)? = Some(Open { tx, shared });
    Ok(())
}

#[tauri::command]
pub fn preview_control(app: AppHandle, control: Control) {
    app.state::<Preview>().send(match control {
        Control::Play => Msg::Play,
        Control::Pause => Msg::Pause,
        Control::Seek { ms } => Msg::Seek(ms),
        Control::Volume { volume } => Msg::Volume(volume),
    });
}

/// Quadro novo em JPEG (vazio = nenhum desde a última vez). A janela chama sempre, também na
/// música: é como a prévia sabe que alguém está olhando.
#[tauri::command]
pub fn preview_frame(app: AppHandle) -> tauri::ipc::Response {
    let preview = app.state::<Preview>();
    let jpeg = preview
        .0
        .lock()
        .ok()
        .and_then(|o| {
            let mut s = o.as_ref()?.shared.lock().ok()?;
            s.asked = Some(Instant::now());
            Some(std::mem::take(&mut s.jpeg))
        })
        .unwrap_or_default();
    tauri::ipc::Response::new(jpeg)
}

#[tauri::command]
pub fn preview_close(app: AppHandle) {
    if let Ok(mut o) = app.state::<Preview>().0.lock() {
        *o = None;
    }
}

/// As configurações gerais mudaram (saídas, volumes).
pub fn settings_changed(app: &AppHandle, g: &GeneralSettings) {
    app.state::<Preview>().send(Msg::General(Box::new(crate::sound::direct(g.clone()))));
}

/// Volume do canal Visualizar e da saída do técnico (tela de Som), de 0 a 1 cada.
fn gain(g: &GeneralSettings) -> (f32, f32) {
    let own = if g.sound.preview_muted { 0 } else { g.sound.preview_volume.min(100) };
    (own as f32 / 100.0, g.tech_volume() as f32 / 100.0)
}

struct Job {
    app: AppHandle,
    id: i64,
    path: String,
    video: bool,
    hwdec: bool,
    volume: u8,
    gain: (f32, f32),
    tech: Option<String>,
    church: Option<String>,
}

impl Job {
    fn run(mut self, api: Arc<Api>, rx: &Receiver<Msg>, shared: &Mutex<Shared>) -> Result<(), String> {
        // Nasce sem som (`audio: false` não abre saída nenhuma); `listen` liga se puder.
        let mut p = Player::new(api, &PlayerOptions { audio: false, hwdec: self.hwdec, video: self.video, device: self.tech.clone() }).map_err(err)?;
        self.loud(&mut p);
        let mut default = default_sink();
        let mut ear = self.listen(&mut p, default.as_deref(), None);
        p.load(&self.path, false).map_err(err)?;
        p.set_paused(false);
        tracing::debug!(target: "lumen::som", "visualizando {} (som do técnico: {ear:?})", self.path);
        let mut playing = true;
        let (mut stale, mut sent) = (false, Instant::now() - EVERY);
        let (mut told, mut told_at) = (None, Instant::now());
        let (mut looked, mut asked) = (Instant::now(), Instant::now());
        loop {
            match rx.recv_timeout(Duration::from_millis(10)) {
                Ok(Msg::Play) => {
                    if p.flag("eof-reached") == Some(true) {
                        p.seek_ms(0);
                    }
                    playing = true;
                    p.set_paused(false);
                }
                Ok(Msg::Pause) => {
                    playing = false;
                    p.set_paused(true);
                }
                Ok(Msg::Seek(ms)) => p.seek_ms(ms),
                Ok(Msg::Volume(v)) => {
                    self.volume = v;
                    self.loud(&mut p);
                }
                Ok(Msg::General(g)) => {
                    self.gain = gain(&g);
                    self.loud(&mut p);
                    if (&self.tech, &self.church) != (&g.tech_device, &g.audio_device) {
                        (self.tech, self.church) = (g.tech_device, g.audio_device);
                        default = default_sink();
                        ear = self.listen(&mut p, default.as_deref(), None);
                    }
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return Ok(()),
            }
            if self.video {
                stale |= p.render((MAX_W, MAX_H));
                if stale && sent.elapsed() >= EVERY {
                    stale = false;
                    sent = Instant::now();
                    let jpeg = picture(&p);
                    if let Ok(mut s) = shared.lock() {
                        s.jpeg = jpeg;
                    }
                }
            } else {
                p.drain_events();
            }
            if meter::watched() && asked.elapsed() > Duration::from_millis(60) {
                asked = Instant::now();
                p.ask_sound();
                let on = playing && ear == Ear::Ok && p.flag("eof-reached") != Some(true);
                if let Some(db) = p.peak_db().filter(|_| on) {
                    meter::put(meter::PREVIEW, meter::scale(db, self.volume as f32 * self.gain.0));
                }
            }
            // Tirou o fone: o sistema levaria o som para a saída padrão.
            if looked.elapsed() > Duration::from_millis(500) {
                looked = Instant::now();
                ear = self.listen(&mut p, default.as_deref(), Some(ear));
                if shared.lock().ok().and_then(|s| s.asked).is_some_and(|t| t.elapsed() > ABANDONED) {
                    tracing::debug!(target: "lumen::som", "visualizar: a janela saiu, terminando");
                    return Ok(());
                }
            }
            if told_at.elapsed() > Duration::from_millis(200) {
                told_at = Instant::now();
                let ended = p.flag("eof-reached") == Some(true);
                let now = State { id: self.id, playing: playing && !ended, position_ms: p.position_ms().unwrap_or(0), ended, ear };
                if told.as_ref() != Some(&now) {
                    let _ = self.app.emit_to("main", "preview", &now);
                    told = Some(now);
                }
            }
        }
    }

    fn loud(&self, p: &mut Player) {
        let v = self.volume as f32 * self.gain.0 * self.gain.1;
        p.set_volume(v.round() as u8, v <= 0.0);
    }

    /// Liga ou desliga o som conforme as saídas de agora.
    fn listen(&self, p: &mut Player, default: Option<&str>, was: Option<Ear>) -> Ear {
        let found: Vec<String> = p.audio_devices().into_iter().map(|d| d.name).collect();
        let now = ear(self.tech.as_deref(), self.church.as_deref(), default, &found);
        if was != Some(now) {
            if now == Ear::Ok {
                p.set_device(self.tech.as_deref());
                p.set("aid", "auto");
            } else {
                p.set("aid", "no");
            }
        } else if now == Ear::Ok {
            // O sistema pode ter posto no mudo.
            lumen_render::sound::heal(p, false, true);
        }
        now
    }
}

/// O quadro de agora, pequeno e em pé.
fn picture(p: &Player) -> Vec<u8> {
    let img = lumen_frames::Image { w: p.frame_w, h: p.frame_h, stride: p.stride, data: p.frame() };
    let (rgb, w, h) = lumen_frames::rgbx_to_rgb(&img, MAX_W, MAX_H);
    let (rgb, w, h) = if p.turn() == 0 { (rgb, w, h) } else { lumen_frames::turn_rgb(rgb, w, h, p.turn()) };
    lumen_frames::encode_jpeg(&rgb, w, h)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preview_never_sounds_in_the_church() {
        let found = ["pipewire/usb".to_string(), "pipewire/p2".into(), "pulse/p2".into()];
        let e = |tech, church, default| ear(tech, church, default, &found);
        assert_eq!(e(None, None, None), Ear::Unset);
        assert_eq!(e(Some("pipewire/fone"), None, None), Ear::Missing);
        assert_eq!(e(Some("pipewire/usb"), Some("pipewire/p2"), None), Ear::Ok);
        assert_eq!(e(Some("pipewire/p2"), Some("pulse/p2"), None), Ear::Church);
        // A igreja usa a padrão do sistema.
        assert_eq!(e(Some("pipewire/p2"), None, Some("p2")), Ear::Church);
        assert_eq!(e(Some("pipewire/usb"), None, Some("p2")), Ear::Ok);
    }

    #[test]
    fn reads_the_default_output() {
        let text = "id 52, type PipeWire:Interface:Node\n    node.description = \"Fone\"\n  * node.name = \"alsa_output.pci-0000\"\n";
        assert_eq!(sink_name(text).as_deref(), Some("alsa_output.pci-0000"));
        assert_eq!(sink_name("nada"), None);
    }
}
