//! Saída de som (Configurações › Vídeos e imagens).
//!
//! A música e, quando o telão principal não toca, o som do vídeo saem daqui:
//! dois players da libmpv sem imagem, no aparelho escolhido. O telão nativo
//! toca o som do próprio vídeo (fica junto da imagem), no mesmo aparelho.
//! Sem libmpv, tudo continua com a interface (`AudioPlayer.svelte`).
//!
//! Os sons do quiz (tique-taque, passagem, plim, fanfarra, pop: `lumen_core::interactive::QuizCues`
//! diz quando) também saem daqui, no mesmo aparelho; sem libmpv, `quizsound.svelte.ts`.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use lumen_core::interactive::{Cue, QuizCues, Showing};
use lumen_core::model::{FooterKind, Layer, LiveState, MediaRef, OutputMode, Playback};
use lumen_core::MediaKind;
use lumen_render::mpv::Api;
use lumen_render::sound::{test_tone, AudioDevice, Effects, Track};
use serde::Serialize;
use tauri::{AppHandle, Manager};

use crate::AppState;

enum Msg {
    State(Box<LiveState>),
    Device(Option<String>),
    /// Sons do quiz ligados e o volume (Configurações gerais).
    Quiz(bool, u8),
    /// Começo suave da música e do vídeo, em ms.
    Fade(u16),
    Test,
    Devices(Sender<Vec<AudioDevice>>),
}

#[derive(Default)]
pub struct Sound {
    tx: Mutex<Option<Sender<Msg>>>,
    available: AtomicBool,
}

impl Sound {
    fn send(&self, m: Msg) -> bool {
        self.tx.lock().ok().and_then(|t| t.as_ref().map(|t| t.send(m).is_ok())).unwrap_or(false)
    }
}

/// Começa a tocar (se houver libmpv) e passa a seguir o estado ao vivo.
pub fn start(app: &AppHandle) {
    let Some(api) = lumen_render::mpv::api() else {
        tracing::info!("sem libmpv: a música toca pela janela do operador");
        return;
    };
    let general = crate::load_general(&app.state::<AppState>().engine.db());
    let device = general.audio_device;
    let quiz = (general.quiz_sound, general.quiz_volume);
    let fade = general.sound_fade_ms;
    let (tx, rx) = mpsc::channel();
    let sound = app.state::<Sound>();
    sound.available.store(true, Ordering::Relaxed);
    if let Ok(mut t) = sound.tx.lock() {
        *t = Some(tx.clone());
    }
    let app2 = app.clone();
    let spawned = std::thread::Builder::new().name("som".into()).spawn(move || run(app2, api, device, quiz, fade, rx));
    if let Err(e) = spawned {
        tracing::warn!("som: {e}");
        sound.available.store(false, Ordering::Relaxed);
        return;
    }
    let mut srx = app.state::<AppState>().engine.subscribe();
    tauri::async_runtime::spawn(async move {
        while srx.changed().await.is_ok() {
            let st = srx.borrow_and_update().clone();
            if tx.send(Msg::State(Box::new(st))).is_err() {
                break;
            }
        }
    });
}

pub fn set_device(app: &AppHandle, device: Option<String>) {
    app.state::<Sound>().send(Msg::Device(device));
}

/// Começo suave, em ms (0 = na hora).
pub fn set_fade(app: &AppHandle, ms: u16) {
    app.state::<Sound>().send(Msg::Fade(ms));
}

/// Sons do quiz ligados ou não, e o volume.
pub fn set_quiz(app: &AppHandle, on: bool, volume: u8) {
    app.state::<Sound>().send(Msg::Quiz(on, volume));
}

/// Os sons do quiz (`scripts/sons-quiz.py`), os mesmos que a interface usa.
const QUIZ_SOUNDS: [(Cue, &str, &[u8]); 6] = [
    (Cue::Tick, "tique.wav", include_bytes!("../../src/lib/assets/sons/tique.wav")),
    (Cue::Tock, "taque.wav", include_bytes!("../../src/lib/assets/sons/taque.wav")),
    (Cue::Whoosh, "passagem.wav", include_bytes!("../../src/lib/assets/sons/passagem.wav")),
    (Cue::Ding, "plim.wav", include_bytes!("../../src/lib/assets/sons/plim.wav")),
    (Cue::Fanfare, "fanfarra.wav", include_bytes!("../../src/lib/assets/sons/fanfarra.wav")),
    (Cue::Pop, "entrou.wav", include_bytes!("../../src/lib/assets/sons/entrou.wav")),
];

/// A libmpv toca de um arquivo: grava os sons do quiz na pasta de cache (só se mudaram).
fn quiz_files(app: &AppHandle) -> Option<Vec<(Cue, String)>> {
    let dir: PathBuf = app.path().app_cache_dir().ok()?.join("sons-quiz");
    std::fs::create_dir_all(&dir).ok()?;
    let mut out = Vec::new();
    for (cue, name, bytes) in QUIZ_SOUNDS {
        let path = dir.join(name);
        if std::fs::read(&path).ok().as_deref() != Some(bytes) {
            if let Err(e) = std::fs::write(&path, bytes) {
                tracing::warn!("sons do quiz: {e}");
                return None;
            }
        }
        out.push((cue, path.to_string_lossy().into_owned()));
    }
    Some(out)
}

fn run(app: AppHandle, api: Arc<Api>, mut device: Option<String>, mut quiz: (bool, u8), fade: u16, rx: Receiver<Msg>) {
    let tracks = Track::new(api.clone(), device.as_deref()).and_then(|m| Ok((m, Track::new(api.clone(), device.as_deref())?)));
    let (mut music, mut video) = match tracks {
        Ok(t) => t,
        Err(e) => {
            tracing::warn!("som: {e}; a música toca pela janela do operador");
            let sound = app.state::<Sound>();
            sound.available.store(false, Ordering::Relaxed);
            if let Ok(mut t) = sound.tx.lock() {
                *t = None;
            }
            return;
        }
    };
    let mut fade = fade as u64;
    music.set_fade(fade);
    video.set_fade(fade);
    if tracing::enabled!(target: "lumen::som", tracing::Level::DEBUG) {
        let list: Vec<String> = music.devices().into_iter().map(|d| d.description).collect();
        tracing::debug!(
            target: "lumen::som",
            "som pronto · aparelho: {} · encontrados: {}",
            device.as_deref().unwrap_or("padrão do sistema"),
            list.join(", ")
        );
    }
    let media_dir = crate::media::media_dir(&app).unwrap_or_default();
    let mut st = app.state::<AppState>().engine.snapshot();
    // Sons do quiz: os players abrem quando o quiz aparece pela primeira vez (quem não usa o quiz
    // não fica com seis players parados). Sem eles, o quiz fica mudo.
    let mut files: Vec<(Cue, String)> = Vec::new();
    let mut effects: Option<Effects> = None;
    let mut effects_tried = false;
    let mut cues = QuizCues::default();
    // Quem toca o som do vídeo, para anotar só quando muda.
    let mut here_was = false;
    loop {
        // Com o quiz no ar, olha mais vezes (o tique-taque bate a cada segundo, na hora).
        // No começo suave, 30 vezes por segundo: o som sobe sem degraus.
        let now = lumen_core::engine::now_ms();
        let rising = |on: bool, pb: &Playback| on && pb.playing && pb.position_at(now) < fade;
        let wait = if rising(st.live_audio.is_some(), &st.audio_playback) || rising(st.live_media.is_some(), &st.playback) {
            33
        } else if st.interactive.showing == Some(Showing::Quiz) {
            100
        } else {
            400
        };
        match rx.recv_timeout(Duration::from_millis(wait)) {
            Ok(Msg::State(s)) => st = *s,
            Ok(Msg::Quiz(on, volume)) => quiz = (on, volume),
            Ok(Msg::Fade(ms)) => {
                fade = ms as u64;
                music.set_fade(fade);
                video.set_fade(fade);
            }
            Ok(Msg::Device(d)) => {
                if d != device {
                    tracing::debug!(target: "lumen::som", "aparelho de som: {}", d.as_deref().unwrap_or("padrão do sistema"));
                    music.set_device(d.as_deref());
                    video.set_device(d.as_deref());
                    if let Some(fx) = &mut effects {
                        fx.set_device(d.as_deref());
                    }
                    device = d;
                }
            }
            Ok(Msg::Test) => {
                let (api, d) = (api.clone(), device.clone());
                std::thread::spawn(move || {
                    if let Err(e) = test_tone(api, d.as_deref()) {
                        tracing::warn!("testar o som: {e}");
                    }
                });
            }
            Ok(Msg::Devices(reply)) => {
                let _ = reply.send(music.devices());
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
        let now = lumen_core::engine::now_ms();
        // O interativo aparece no telão (logo, fundo e preto o cobrem).
        let visible = matches!(st.mode, OutputMode::Normal | OutputMode::Clear);
        let due = cues.update(&st.interactive, visible, now);
        if !effects_tried && st.interactive.showing == Some(Showing::Quiz) {
            effects_tried = true;
            files = quiz_files(&app).unwrap_or_default();
            let paths: Vec<String> = files.iter().map(|(_, p)| p.clone()).collect();
            match Effects::new(api.clone(), device.as_deref(), &paths) {
                Ok(e) if !paths.is_empty() => effects = Some(e),
                Ok(_) => {}
                Err(e) => tracing::warn!("sons do quiz: {e}"),
            }
        }
        if let Some(fx) = &mut effects {
            for cue in due {
                tracing::debug!(target: "lumen::som", "som do quiz: {cue:?}");
                if let (true, 1..) = quiz {
                    if let Some(i) = files.iter().position(|(c, _)| *c == cue) {
                        fx.play(i, quiz.1);
                    }
                }
            }
            fx.drain();
        }
        match &st.live_audio {
            Some(a) => music.follow(&path(&media_dir, a), a.looped, &st.audio_playback, a.duration_ms, now),
            None => music.stop(),
        }
        let here = video_here(&app, &st, device.is_some());
        if here.is_some() != here_was {
            here_was = here.is_some();
            tracing::debug!(target: "lumen::som", "som do vídeo: {}", if here_was { "sai por aqui (telão principal não toca)" } else { "não sai por aqui" });
        }
        match here {
            Some(v) => video.follow(&path(&media_dir, v), v.looped, &st.playback, v.duration_ms, now),
            None => video.stop(),
        }
    }
}

fn path(dir: &Path, m: &MediaRef) -> String {
    dir.join(&m.file).to_string_lossy().into_owned()
}

/// O som do vídeo sai daqui? Só quando o telão principal não toca: fechado,
/// ou aberto na versão web com um aparelho escolhido (a WebView só usa o padrão).
/// As mesmas regras que escondem o vídeo no telão calam o som.
fn video_here<'a>(app: &AppHandle, st: &'a LiveState, chosen: bool) -> Option<&'a MediaRef> {
    let v = st.live_media.as_ref().filter(|m| m.kind == MediaKind::Video && st.live_camera.is_none())?;
    if !matches!(st.mode, OutputMode::Normal | OutputMode::Clear) {
        return None;
    }
    // Versículo no ar com o vídeo embaixo: o telão mostra o fundo da Bíblia.
    let verse = st.mode == OutputMode::Normal
        && st.live_slide.as_ref().is_some_and(|s| s.footer_kind == FooterKind::Reference && !s.text.trim().is_empty());
    if verse && !st.above(Layer::Media, Layer::Text) {
        return None;
    }
    let native = app.state::<crate::native::Native>().is_open("main");
    let web = app.get_webview_window(&crate::screens::label_for("main")).is_some();
    if native || (web && !chosen) {
        return None;
    }
    Some(v)
}

#[derive(Serialize)]
pub struct SoundInfo {
    /// Há libmpv: o som sai pelo programa (e dá para escolher o aparelho).
    available: bool,
    devices: Vec<AudioDevice>,
}

#[tauri::command]
pub fn sound_info(app: AppHandle) -> SoundInfo {
    let sound = app.state::<Sound>();
    let (tx, rx) = mpsc::channel();
    let devices = if sound.send(Msg::Devices(tx)) { rx.recv_timeout(Duration::from_secs(2)).unwrap_or_default() } else { vec![] };
    SoundInfo { available: sound.available.load(Ordering::Relaxed), devices }
}

/// Bipe curto no aparelho escolhido.
#[tauri::command]
pub fn sound_test(app: AppHandle) -> Result<(), String> {
    if app.state::<Sound>().send(Msg::Test) {
        Ok(())
    } else {
        Err("O som precisa da libmpv (vem junto do programa instalado).".into())
    }
}
