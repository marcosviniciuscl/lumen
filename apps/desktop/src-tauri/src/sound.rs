//! Saída de som (tela de Som; as regras de para onde vai cada canal são do `lumen_core::mixer`).
//!
//! A música e, quando o telão principal não toca, o som do vídeo saem daqui:
//! dois players da libmpv sem imagem, no aparelho escolhido. O telão nativo
//! toca o som do próprio vídeo (fica junto da imagem), no mesmo aparelho.
//! Sem libmpv, tudo continua com a interface (`AudioPlayer.svelte`).
//!
//! Os sons do quiz (tique-taque, passagem, plim, fanfarra, pop: `lumen_core::interactive::QuizCues`
//! diz quando) também saem daqui, no mesmo aparelho; sem libmpv, `quizsound.svelte.ts`.
//!
//! **Várias saídas:** cada canal tem o som principal (na saída da igreja, mudo se ela não estiver
//! marcada) e mais um player por saída marcada, que anda junto com o principal (`Track::chase`). O
//! do navegador passa pelo PipeWire (`lumen_render::route`).

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use lumen_core::interactive::{Cue, QuizCues, Showing};
use lumen_core::mixer::{sink, Captured, Channel, Play, When};
use lumen_core::model::{FooterKind, Layer, LiveState, MediaRef, OutputMode, Playback};
use lumen_core::settings::GeneralSettings;
use lumen_core::MediaKind;
use lumen_render::mpv::Api;
use lumen_render::computer::Program;
#[cfg(not(windows))]
use lumen_render::computer::{supported, ComputerSound};
#[cfg(not(windows))]
use lumen_render::route::BrowserRoute;
use lumen_render::route::Leg;
#[cfg(windows)]
use lumen_render::wasapi::{supported, BrowserRoute, ComputerSound};
use lumen_render::sound::{meter, test_tone, AudioDevice, Effects, Lead, Track, SCREEN};
use serde::Serialize;
use tauri::{AppHandle, Manager};

use crate::AppState;

enum Msg {
    State(Box<LiveState>),
    General(Box<GeneralSettings>),
    /// Bipe num aparelho, no volume dele.
    Test(Option<String>, u8),
    /// O navegador vai abrir: a saída dele existe?
    Browser(Sender<bool>),
    Devices(Sender<Vec<AudioDevice>>),
}

#[derive(Default)]
pub struct Sound {
    tx: Mutex<Option<Sender<Msg>>>,
    available: AtomicBool,
    /// O navegador toca pela saída própria (`route.rs`).
    routed: AtomicBool,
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
    lumen_render::mpv::set_limit(general.sound.limit);
    let (tx, rx) = mpsc::channel();
    let sound = app.state::<Sound>();
    sound.available.store(true, Ordering::Relaxed);
    if let Ok(mut t) = sound.tx.lock() {
        *t = Some(tx.clone());
    }
    let app2 = app.clone();
    let spawned = std::thread::Builder::new().name("som".into()).spawn(move || run(app2, api, general, rx));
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

/// A caixa da igreja enquanto o som do computador passa pelo Lumen: o padrão do sistema é a saída
/// muda, então os sons do Lumen vão direto ao aparelho.
static CHURCH_NOW: Mutex<Option<String>> = Mutex::new(None);

/// As configurações com o aparelho da igreja que vale agora.
pub fn direct(mut g: GeneralSettings) -> GeneralSettings {
    if let Some(d) = CHURCH_NOW.lock().ok().and_then(|c| c.clone()) {
        g.audio_device = Some(d);
    }
    g
}

/// A caixa da igreja com o som do computador passando por aqui (`None`: a escolhida serve).
fn church_now(chosen: Option<&str>, outputs: &[String], real: Option<String>) -> Option<String> {
    let fits = match chosen {
        None => false,
        // Direto no ALSA, não passa pelo PipeWire: nada a trocar.
        Some(d) => !wired(d) || outputs.iter().any(|o| o == sink(d)),
    };
    if fits { chosen.map(str::to_string) } else { real.map(|r| format!("{WIRE}/{r}")) }
}

/// Os programas do computador, para a tela de Som.
static PROGRAMS: Mutex<(bool, Vec<Program>)> = Mutex::new((false, vec![]));

/// As configurações gerais mudaram.
pub fn settings_changed(app: &AppHandle, g: &GeneralSettings) {
    lumen_render::mpv::set_limit(g.sound.limit);
    app.state::<Sound>().send(Msg::General(Box::new(g.clone())));
}

/// Abre a saída própria do navegador (no Windows, passa a levar o som dele às saídas marcadas).
/// `false`: sem PipeWire, ele toca direto na da igreja.
#[cfg(any(target_os = "linux", windows))]
pub fn browser_sink(app: &AppHandle) -> bool {
    let (tx, rx) = mpsc::channel();
    app.state::<Sound>().send(Msg::Browser(tx)) && rx.recv_timeout(Duration::from_secs(4)).unwrap_or(false)
}

/// O navegador já toca pela saída própria? (trocar de aparelho não precisa reabrir as páginas)
pub fn browser_routed(app: &AppHandle) -> bool {
    app.state::<Sound>().routed.load(Ordering::Relaxed)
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

static MUSIC: Lead = Lead::new();

/// Música ou vídeo: o som principal e as outras saídas.
struct Strip {
    main: Track,
    extra: Vec<(Play, Track)>,
    lead: &'static Lead,
}

impl Strip {
    fn new(api: &Arc<Api>, device: Option<&str>, meter: usize, lead: &'static Lead) -> lumen_render::anyhow::Result<Self> {
        let mut main = Track::new(api.clone(), device)?;
        main.lead(meter, lead);
        Ok(Self { main, extra: vec![], lead })
    }

    fn set_fade(&mut self, ms: u64) {
        self.main.set_fade(ms);
        self.extra.iter_mut().for_each(|(_, t)| t.set_fade(ms));
    }

    /// Abre e fecha players para ficar com estas saídas.
    fn set_extra(&mut self, api: &Arc<Api>, plays: Vec<Play>, fade: u64) {
        let mut old = std::mem::take(&mut self.extra);
        for p in plays {
            let track = match old.iter().position(|(o, _)| o.device == p.device) {
                Some(i) => old.swap_remove(i).1,
                None => match Track::new(api.clone(), p.device.as_deref()) {
                    Ok(mut t) => {
                        t.set_fade(fade);
                        t
                    }
                    Err(e) => {
                        tracing::warn!("som: {e}");
                        continue;
                    }
                },
            };
            self.extra.push((p, track));
        }
    }

    /// `main`: o som principal sai daqui (o do vídeo pode sair do telão). `gain`: da igreja e, por
    /// cima de todas as saídas, o que a cena pede.
    fn follow(&mut self, file: &str, m: &MediaRef, pb: &Playback, now: u64, main: bool, (church, scene): (f32, f32)) {
        let (looped, duration_ms) = (m.looped, m.duration_ms);
        if main {
            self.main.set_gain(church);
            self.main.set_scene(scene);
            self.main.follow(file, looped, pb, duration_ms, now);
        } else {
            self.main.stop();
        }
        for (p, t) in &mut self.extra {
            t.set_gain(p.volume as f32 / 100.0);
            t.set_scene(scene);
            t.follow(file, looped, pb, duration_ms, now);
            t.chase(self.lead, pb.playing, looped.then_some(duration_ms as f64 / 1000.0));
        }
    }

    fn stop(&mut self) {
        self.main.stop();
        self.extra.iter_mut().for_each(|(_, t)| t.stop());
    }
}

/// Para onde vai cada som agora.
#[derive(Default, PartialEq, Clone)]
struct Plan {
    video: Vec<Play>,
    music: Vec<Play>,
    quiz: Vec<Play>,
    browser: Vec<Leg>,
}

impl Plan {
    fn new(g: &GeneralSettings, found: &[String], default: Option<&str>) -> Self {
        let extra = |c| g.extra_plays(c, found, default);
        let mut browser: Vec<Leg> = vec![];
        let church = g.church_volume(Channel::Browser);
        if church > 0 {
            browser.push((g.audio_device.as_deref().filter(|d| wired(d)).map(|d| sink(d).to_string()), church));
        }
        for p in extra(Channel::Browser) {
            if let Some(d) = p.device.as_deref().filter(|d| wired(d)) {
                browser.push((Some(sink(d).to_string()), p.volume));
            }
        }
        Self { video: extra(Channel::Video), music: extra(Channel::Music), quiz: extra(Channel::Quiz), browser }
    }
}

/// O sistema de som por onde o Lumen leva o navegador e os programas, no nome dos aparelhos.
const WIRE: &str = if cfg!(windows) { "wasapi" } else { "pipewire" };

/// O PipeWire só leva a aparelhos dele (e aos do PulseAudio, que são os mesmos). No Windows, o WASAPI.
fn wired(d: &str) -> bool {
    match d.split_once('/') {
        Some((by, _)) => by == WIRE || (by == "pulse" && !cfg!(windows)),
        None => false,
    }
}

/// Alguma saída além da da igreja está em uso? Só aí é preciso vigiar os aparelhos.
fn many(g: &GeneralSettings) -> bool {
    let r = &g.sound.routes;
    [&r.video, &r.music, &r.quiz, &r.browser].iter().any(|l| l.iter().any(|i| i != lumen_core::mixer::CHURCH))
}

/// O som do computador não abriu: espera isto para tentar de novo.
const PC_RETRY: Duration = Duration::from_secs(10);

/// De quanto em quanto confere se os aparelhos continuam ligados.
const LOOK: Duration = Duration::from_secs(3);

fn run(app: AppHandle, api: Arc<Api>, mut g: GeneralSettings, rx: Receiver<Msg>) {
    let dev = g.audio_device.clone();
    let strips = Strip::new(&api, dev.as_deref(), meter::MUSIC, &MUSIC)
        .and_then(|m| Ok((m, Strip::new(&api, dev.as_deref(), meter::VIDEO, &SCREEN)?)));
    let (mut music, mut video) = match strips {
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
    let mut fade = g.sound_fade_ms as u64;
    music.set_fade(fade);
    video.set_fade(fade);
    if tracing::enabled!(target: "lumen::som", tracing::Level::DEBUG) {
        let list: Vec<String> = music.main.devices().into_iter().map(|d| d.description).collect();
        tracing::debug!(
            target: "lumen::som",
            "som pronto · aparelho: {} · encontrados: {}",
            g.audio_device.as_deref().unwrap_or("padrão do sistema"),
            list.join(", ")
        );
    }
    let media_dir = crate::media::media_dir(&app).unwrap_or_default();
    let mut st = app.state::<AppState>().engine.snapshot();
    // Sons do quiz: os players abrem quando o quiz aparece pela primeira vez (quem não usa o quiz
    // não fica com seis players parados). Sem eles, o quiz fica mudo.
    let mut files: Vec<(Cue, String)> = Vec::new();
    let mut effects: Option<Effects> = None;
    let mut more_effects: Vec<(Play, Effects)> = Vec::new();
    let mut effects_tried = false;
    let mut cues = QuizCues::default();
    // Quem toca o som do vídeo, para anotar só quando muda.
    let mut here_was = false;
    let mut plan = Plan::default();
    let mut looked: Option<Instant> = None;
    let mut route: Option<BrowserRoute> = None;
    // Quanto da música a cena no ar deixa (sobe e desce em cerca de 1 s).
    let mut scene = 1.0f32;
    let mut ticked = Instant::now();
    // O telão principal segue as cenas? (Telas; só importa se alguma cena mexe no som)
    let mut follows = false;
    let mut asked: Option<Instant> = None;
    // O som do computador inteiro. `g` leva o aparelho da igreja que vale agora; `saved`, o escolhido.
    let mut saved = g.clone();
    let mut pc: Option<ComputerSound> = None;
    let mut pc_tried: Option<Instant> = None;
    // Janelas capturadas: o som do programa delas segue a fonte no telão.
    let mut captured: Vec<Captured> = vec![];
    let mut scene_outs: Vec<String> = vec![];
    let mut linked_at: Option<Instant> = None;
    let gains: RefCell<HashMap<String, (f32, Instant)>> = RefCell::default();
    let mut faded = Instant::now();
    let mut fading;
    // Uma queda com a chave ligada deixou programas em outra saída: devolve conforme eles abrem.
    #[cfg(windows)]
    let mut mending = Some(Instant::now() - LOOK);
    loop {
        #[cfg(windows)]
        if !saved.sound.computer && mending.is_some_and(|t| t.elapsed() >= LOOK) {
            mending = lumen_render::wasapi::mend().then(Instant::now);
        }
        if pc.as_mut().is_some_and(|p| !p.alive()) || (pc.is_some() && !saved.sound.computer) {
            // Desligou a chave, ou o sistema de som reiniciou.
            pc = None;
            pc_tried = None;
            tracing::debug!(target: "lumen::som", "som do computador: voltou ao normal");
        }
        let mut fresh = false;
        if saved.sound.computer && pc.is_none() && pc_tried.is_none_or(|t| t.elapsed() > PC_RETRY) {
            pc_tried = Some(Instant::now());
            pc = ComputerSound::open();
            fresh = pc.is_some();
            if !fresh {
                tracing::warn!("som do computador: não deu para abrir (no Linux, falta o PipeWire?)");
            }
        }
        let now_on = pc.as_ref().and_then(|p| church_now(saved.audio_device.as_deref(), &p.outputs(), p.real_default()));
        let device = now_on.clone().or_else(|| saved.audio_device.clone());
        if device != g.audio_device {
            let d = device.as_deref();
            tracing::debug!(target: "lumen::som", "aparelho de som: {}", d.unwrap_or("padrão do sistema"));
            music.main.set_device(d);
            video.main.set_device(d);
            if let Some(fx) = &mut effects {
                fx.set_device(d);
            }
            g.audio_device = device;
            looked = None;
        }
        let told = CHURCH_NOW.lock().map(|mut c| std::mem::replace(&mut *c, now_on.clone()) != now_on).unwrap_or(false);
        if told {
            // O telão e o Visualizar também precisam saber.
            crate::native::refresh(&app);
            crate::preview::settings_changed(&app, &saved);
        }
        if let Some(p) = &mut pc {
            if fresh {
                // Só agora: os sons do Lumen já estão direto na caixa.
                p.take();
                tracing::debug!(target: "lumen::som", "som do computador: passando pelo Lumen");
            }
            let found: Vec<String> = p.outputs().iter().flat_map(|o| [format!("{WIRE}/{o}"), format!("pulse/{o}")]).collect();
            if linked_at.is_none_or(|t| t.elapsed() > Duration::from_secs(1)) {
                linked_at = Some(Instant::now());
                captured = crate::capture::captured(&app);
                scene_outs = crate::screens::outputs(&app.state::<AppState>()).into_iter().filter(|o| o.scenes).map(|o| o.id).collect();
            }
            // O som da janela capturada entra e sai suave com ela (cerca de meio segundo).
            let air = lumen_core::scenes::cameras_on_air(&st, if st.scene_set.on { &scene_outs } else { &[] });
            let step = faded.elapsed().as_secs_f32() / 0.5;
            faded = Instant::now();
            p.apply(|name| {
                let gain = g.let_out(name, &captured, &air).map(|on| {
                    let want = f32::from(u8::from(on));
                    let mut all = gains.borrow_mut();
                    let now = all.entry(name.to_string()).or_insert((want, Instant::now()));
                    // Um programa com vários sons pergunta várias vezes na mesma volta.
                    if now.1 != faded {
                        *now = (now.0 + (want - now.0).clamp(-step, step), faded);
                    }
                    now.0
                });
                program_legs(&g, name, &found, gain)
            });
            gains.borrow_mut().retain(|_, (_, at)| *at == faded);
            fading = gains.borrow().values().any(|(v, _)| *v > 0.0 && *v < 1.0);
            p.listen();
            if let Ok(mut f) = FOLLOWS.lock() {
                let names = p.programs(|_| 0);
                let list = |n: &str| g.sources_of(n, &captured).into_iter().map(|(id, when)| Follow { program: n.to_string(), on: when == When::Always || (when == When::OnAir && air.contains(&id)), id, when }).collect::<Vec<_>>();
                *f = names.iter().flat_map(|n| list(&n.name)).collect();
            }
        } else {
            fading = false;
            if let Ok(mut f) = FOLLOWS.lock() {
                f.clear();
            }
        }
        if let Ok(mut l) = PROGRAMS.lock() {
            let volume = |n: &str| Some(g.program(n)).filter(|p| !p.muted).map_or(0, |p| p.volume);
            *l = (pc.is_some(), pc.as_ref().map(|p| p.programs(volume)).unwrap_or_default());
        }
        let uses = st.scene_set.on && st.scene_set.scenes.iter().any(|s| s.sound.music() < 1.0);
        if uses && asked.is_none_or(|t| t.elapsed() > LOOK) {
            asked = Some(Instant::now());
            follows = crate::screens::outputs(&app.state::<AppState>()).iter().any(|o| o.id == "main" && o.scenes);
        }
        // Com o quiz no ar, olha mais vezes (o tique-taque bate a cada segundo, na hora).
        // No começo suave, 30 vezes por segundo: o som sobe sem degraus.
        let now = lumen_core::engine::now_ms();
        let rising = |on: bool, pb: &Playback| on && pb.playing && pb.position_at(now) < fade;
        let playing = (st.live_audio.is_some() && st.audio_playback.playing) || (st.live_media.is_some() && st.playback.playing);
        let wanted = scene_music(&st, follows);
        let wait = if rising(st.live_audio.is_some(), &st.audio_playback) || rising(st.live_media.is_some(), &st.playback) || scene != wanted {
            33
        } else if fading {
            50
        } else if meter::watched() && (playing || route.is_some() || pc.is_some()) {
            60
        } else if st.interactive.showing == Some(Showing::Quiz)
            || (playing && !(music.extra.is_empty() && video.extra.is_empty()))
            || route.as_ref().is_some_and(|r| r.settling())
            || pc.is_some()
        {
            100
        } else {
            400
        };
        match rx.recv_timeout(Duration::from_millis(wait)) {
            Ok(Msg::State(s)) => st = *s,
            Ok(Msg::General(new)) => {
                if new.sound_fade_ms as u64 != fade {
                    fade = new.sound_fade_ms as u64;
                    music.set_fade(fade);
                    video.set_fade(fade);
                }
                // O aparelho muda no começo da volta.
                let device = g.audio_device.take();
                saved = *new;
                g = saved.clone();
                g.audio_device = device;
                looked = None;
            }
            Ok(Msg::Test(device, volume)) => {
                let api = api.clone();
                std::thread::spawn(move || {
                    if let Err(e) = test_tone(api, device.as_deref(), volume) {
                        tracing::warn!("testar o som: {e}");
                    }
                });
            }
            Ok(Msg::Devices(reply)) => {
                let _ = reply.send(music.main.devices());
            }
            Ok(Msg::Browser(reply)) => {
                // Direto na placa (ALSA), o PipeWire não alcança o aparelho.
                let direct = g.audio_device.as_deref().is_some_and(|d| !wired(d));
                if route.is_none() && !direct {
                    route = BrowserRoute::open();
                    tracing::debug!(target: "lumen::som", "saída própria do navegador: {}", if route.is_some() { "aberta" } else { "não deu (toca direto na da igreja)" });
                }
                if let Some(r) = &mut route {
                    r.apply(&plan.browser);
                }
                app.state::<Sound>().routed.store(route.is_some(), Ordering::Relaxed);
                let _ = reply.send(route.is_some());
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }

        // Aparelhos que entraram ou saíram: sem o dele, o sistema levaria o som para a saída padrão.
        if looked.is_none() || (many(&g) && looked.is_some_and(|t| t.elapsed() > LOOK)) {
            looked = Some(Instant::now());
            let new = if many(&g) {
                let found: Vec<String> = music.main.devices().into_iter().map(|d| d.name).collect();
                Plan::new(&g, &found, crate::preview::default_sink().as_deref())
            } else {
                Plan::new(&g, &[], None)
            };
            if new != plan {
                let names = |l: &[Play]| l.iter().map(|p| p.id.as_str()).collect::<Vec<_>>().join(", ");
                tracing::debug!(target: "lumen::som", "saídas além da igreja · vídeo: [{}] · música: [{}] · quiz: [{}] · navegador: {}", names(&new.video), names(&new.music), names(&new.quiz), new.browser.len());
                music.set_extra(&api, new.music.clone(), fade);
                video.set_extra(&api, new.video.clone(), fade);
                more_effects.clear();
                effects_tried &= new.quiz.is_empty() || effects.is_some();
                plan = new;
            }
        }
        if let Some(r) = &mut route {
            if !r.alive() {
                // O sistema de som reiniciou: abre a saída do navegador de novo.
                route = BrowserRoute::open();
            }
        }
        if let Some(r) = &mut route {
            r.apply(&plan.browser);
            r.listen();
        }

        let now = lumen_core::engine::now_ms();
        let step = ticked.elapsed().as_secs_f32();
        ticked = Instant::now();
        let wanted = scene_music(&st, follows);
        scene = if st.live_audio.is_some() { scene + (wanted - scene).clamp(-step, step) } else { wanted };

        // O interativo aparece no telão (logo, fundo e preto o cobrem).
        let visible = matches!(st.mode, OutputMode::Normal | OutputMode::Clear);
        let due = cues.update(&st.interactive, visible, now);
        if !effects_tried && st.interactive.showing == Some(Showing::Quiz) {
            effects_tried = true;
            files = quiz_files(&app).unwrap_or_default();
            let paths: Vec<String> = files.iter().map(|(_, p)| p.clone()).collect();
            match Effects::new(api.clone(), g.audio_device.as_deref(), &paths) {
                Ok(e) if !paths.is_empty() => effects = Some(e),
                Ok(_) => {}
                Err(e) => tracing::warn!("sons do quiz: {e}"),
            }
        }
        if effects.is_some() && more_effects.len() != plan.quiz.len() {
            let paths: Vec<String> = files.iter().map(|(_, p)| p.clone()).collect();
            more_effects = plan.quiz.iter().filter_map(|p| Some((p.clone(), Effects::new(api.clone(), p.device.as_deref(), &paths).ok()?))).collect();
        }
        let church = |c| g.church_volume(c) as f32 / 100.0;
        if let Some(fx) = &mut effects {
            let volume = if g.quiz_sound { g.quiz_volume } else { 0 };
            for cue in due {
                tracing::debug!(target: "lumen::som", "som do quiz: {cue:?}");
                let Some(i) = files.iter().position(|(c, _)| *c == cue).filter(|_| volume > 0) else { continue };
                // Sem volume, toca mudo: é esta saída que mede.
                fx.play(i, (volume as f32 * church(Channel::Quiz)).round() as u8);
                for (p, fx) in &mut more_effects {
                    fx.play(i, (volume as u32 * p.volume as u32 / 100) as u8);
                }
            }
            fx.drain(Some(volume));
            more_effects.iter_mut().for_each(|(_, fx)| fx.drain(None));
        }
        match &st.live_audio {
            Some(a) => music.follow(&path(&media_dir, a), a, &st.audio_playback, now, true, (church(Channel::Music), scene)),
            None => music.stop(),
        }
        let on = video_on(&st);
        let here = on.is_some() && !screen_plays(&app, g.audio_device.is_some());
        if here != here_was {
            here_was = here;
            tracing::debug!(target: "lumen::som", "som do vídeo: {}", if here { "sai por aqui (telão principal não toca)" } else { "não sai por aqui" });
        }
        match on {
            Some(v) => video.follow(&path(&media_dir, v), v, &st.playback, now, here, (church(Channel::Video), 1.0)),
            None => video.stop(),
        }
    }
}

/// Para onde vai um programa do computador: nome da caixa no PipeWire e volume.
fn program_legs(g: &GeneralSettings, name: &str, found: &[String], follow: Option<f32>) -> Vec<Leg> {
    let plays = g.program_plays(name, found, follow);
    plays.into_iter().filter_map(|p| Some((Some(sink(p.device.as_deref().filter(|d| wired(d))?).to_string()), p.volume))).collect()
}

/// Quanto da música sobra com a cena que está no telão principal.
fn scene_music(st: &LiveState, follows: bool) -> f32 {
    if !follows {
        return 1.0;
    }
    let program = st.buses.iter().find(|b| b.output == "main").map(|b| b.program.as_str());
    st.scene_set.sound_of(program).music()
}

fn path(dir: &Path, m: &MediaRef) -> String {
    lumen_core::remote::path(dir, &m.file)
}

/// O vídeo que se ouve agora. As mesmas regras que escondem o vídeo no telão calam o som.
fn video_on(st: &LiveState) -> Option<&MediaRef> {
    let v = st.live_media.as_ref().filter(|m| m.kind == MediaKind::Video && st.live_camera.is_none())?;
    if !matches!(st.mode, OutputMode::Normal | OutputMode::Clear) {
        return None;
    }
    // Versículo no ar com o vídeo embaixo: o telão mostra o fundo da Bíblia.
    let verse = st.mode == OutputMode::Normal
        && st.live_slide.as_ref().is_some_and(|s| s.footer_kind == FooterKind::Reference && !s.text.trim().is_empty());
    (!verse || st.above(Layer::Media, Layer::Text)).then_some(v)
}

/// O telão principal toca o som do vídeo? Fechado, não; na versão web com um aparelho escolhido,
/// também não (a WebView só usa o padrão).
fn screen_plays(app: &AppHandle, chosen: bool) -> bool {
    let native = app.state::<crate::native::Native>().is_open("main");
    let web = app.get_webview_window(&crate::screens::label_for("main")).is_some();
    native || (web && !chosen)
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

/// Bipe curto numa saída da tela de Som (sem `out`, na da igreja), no volume dela.
#[tauri::command]
pub fn sound_test(app: AppHandle, out: Option<String>) -> Result<(), String> {
    let g = direct(crate::load_general(&app.state::<AppState>().engine.db()));
    let id = out.unwrap_or_else(|| lumen_core::mixer::CHURCH.into());
    let o = g.sound_outs().into_iter().find(|o| o.id == id).ok_or("Essa saída não existe mais.")?;
    if o.device.is_none() && o.id != lumen_core::mixer::CHURCH {
        return Err(format!("Escolha o aparelho da saída “{}” primeiro.", o.name));
    }
    if app.state::<Sound>().send(Msg::Test(o.device, o.volume)) {
        Ok(())
    } else {
        Err("O som precisa da libmpv (vem junto do programa instalado).".into())
    }
}

/// O som de um programa que segue uma fonte capturada.
#[derive(Debug, Clone, Serialize)]
pub struct Follow {
    program: String,
    /// Id da fonte no estado ao vivo.
    id: String,
    when: When,
    /// Saindo nas caixas agora.
    on: bool,
}

static FOLLOWS: Mutex<Vec<Follow>> = Mutex::new(Vec::new());

#[derive(Serialize)]
pub struct ComputerInfo {
    /// Dá para passar o som do computador por aqui? (Linux com PipeWire, ou Windows)
    supported: bool,
    on: bool,
    programs: Vec<Program>,
    follows: Vec<Follow>,
}

/// O som do computador na tela de Som: os programas abertos e o medidor de cada um.
#[tauri::command(async)]
pub fn sound_programs(app: AppHandle) -> ComputerInfo {
    static TOOLS: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    let tools = *TOOLS.get_or_init(supported);
    let (on, programs) = PROGRAMS.lock().map(|p| p.clone()).unwrap_or_default();
    ComputerInfo { supported: tools && app.state::<Sound>().available.load(Ordering::Relaxed), on, programs, follows: FOLLOWS.lock().map(|f| f.clone()).unwrap_or_default() }
}

/// Os medidores: vídeo, música, quiz, navegador e Visualizar, de 0 a 1. Chamar é o que os liga.
#[tauri::command]
pub fn sound_levels() -> [f32; 5] {
    meter::levels()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn browser_goes_to_every_marked_output() {
        let found = ["p2", "usb"].map(|n| format!("{WIRE}/{n}"));
        let mut g = GeneralSettings::default();
        // Sem nada escolhido, só a padrão do sistema, como antes.
        assert_eq!(Plan::new(&g, &[], None).browser, [(None, 100)]);
        assert!(!many(&g));
        g.audio_device = Some(if cfg!(windows) { found[0].clone() } else { "pulse/p2".into() });
        g.tech_device = Some(found[1].clone());
        g.sound.routes.browser.push("tecnico".into());
        assert!(many(&g));
        let p = Plan::new(&g, &found, None);
        assert_eq!(p.browser, [(Some("p2".into()), 100), (Some("usb".into()), 100)]);
        assert!(p.video.is_empty() && p.music.is_empty());
        g.sound.routes.browser = vec![];
        assert!(Plan::new(&g, &found, None).browser.is_empty());
    }

    #[test]
    fn lumen_plays_straight_in_the_church_box() {
        let outs = ["p2".to_string(), "usb".into()];
        let now = |chosen| church_now(chosen, &outs, Some("p2".into()));
        let p2 = &*format!("{WIRE}/p2");
        assert_eq!(now(None).as_deref(), Some(p2));
        assert_eq!(now(Some("pulse/usb")).as_deref(), Some("pulse/usb"));
        // Tirou a placa escolhida: a igreja continua na padrão, não na saída muda.
        let gone = format!("{WIRE}/sumiu");
        assert_eq!(now(Some(&gone)).as_deref(), Some(p2));
        assert_eq!(now(Some("alsa/hw:0")).as_deref(), Some("alsa/hw:0"));
    }

    #[test]
    fn the_scene_on_air_lowers_the_music() {
        use lumen_core::scenes::{Bus, SceneSound};
        let mut st = LiveState::default();
        st.scene_set.on = true;
        st.scene_set.scenes[0].sound = SceneSound::Mute;
        let id = st.scene_set.scenes[0].id.clone();
        st.buses = vec![Bus { output: "main".into(), program: id.clone(), preview: id, transition_ms: 0, last_ms: 0, held: None }];
        assert_eq!(scene_music(&st, true), 0.0);
        assert_eq!(scene_music(&st, false), 1.0, "o telão não segue as cenas");
        st.buses.clear();
        assert_eq!(scene_music(&st, true), 0.0, "antes da primeira troca, vale a primeira cena");
        st.scene_set.on = false;
        assert_eq!(scene_music(&st, true), 1.0, "com as cenas desligadas, nada muda");
    }
}
