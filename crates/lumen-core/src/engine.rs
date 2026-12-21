//! O [`Engine`] é a fonte da verdade: recebe [`Command`]s (da interface, do
//! app Android, de atalhos, de plugins) e publica um novo [`LiveState`].
//! Quem desenha ou mostra algo só observa o estado via [`Engine::subscribe`].

use crate::db::Db;
use crate::media::MediaKind;
use crate::model::*;
use crate::reference::{self, Reference};
use crate::stage::{Stage, StageMessage};
use crate::{song, Error, Result};
use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex, MutexGuard};
use tokio::sync::watch;
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Command {
    AddSong { song_id: i64 },
    AddBible { reference: String, version: String },
    AddText { title: String, text: String },
    /// Imagem ou vídeo da biblioteca.
    AddMedia { media_id: i64 },
    /// Recarrega uma música do banco (depois de editar a letra).
    RefreshSong { song_id: i64 },
    RemoveItem { item: Uuid },
    MoveItem { item: Uuid, to: usize },
    ClearService,
    SetServiceName { name: String },

    Preview { item: Uuid, slide: usize },
    GoLive { item: Uuid, slide: usize },
    PreviewToLive,
    Next,
    Prev,

    SetMode { mode: OutputMode },
    /// Liga o modo; se já estiver nele, volta ao normal (F1–F4).
    ToggleMode { mode: OutputMode },
    /// Põe uma mídia da biblioteca direto no nível 1 (ex.: fundo em loop),
    /// sem passar pela ordem do culto.
    SetMediaLayer {
        media_id: i64,
        /// Vídeo com som (o celular projetando um vídeo seu); sem isso entra
        /// mudo, como fundo.
        #[serde(default)]
        sound: bool,
    },
    /// Põe a câmera de um celular no nível 1 (tira a foto/vídeo do culto).
    ShowCamera { id: String },
    HideCamera,
    /// Troca a cena das saídas de transmissão.
    SetScene {
        layout: SceneLayout,
        #[serde(default)]
        camera: Option<String>,
    },
    /// Tira só o texto (nível 2).
    ClearText,
    /// Tira só a foto/vídeo (nível 1).
    ClearMedia,
    /// Para a música.
    StopAudio,
    /// Troca o papel de parede (fica salvo).
    SetWallpaper { wallpaper: Background },
    /// Tira texto e mídia: o telão volta ao papel de parede.
    ClearLive,
    SetTransition { transition: Transition, ms: u32 },
    ShowAlert { text: String },
    HideAlert,

    /// Vídeo no ar (`audio: true` para a música).
    MediaPlay {
        #[serde(default)]
        audio: bool,
    },
    MediaPause {
        #[serde(default)]
        audio: bool,
    },
    MediaSeek {
        ms: u64,
        #[serde(default)]
        audio: bool,
    },
    MediaVolume {
        volume: u8,
        #[serde(default)]
        audio: bool,
    },
    MediaMute {
        muted: bool,
        #[serde(default)]
        audio: bool,
    },
    /// Liga/desliga o loop do vídeo de um item.
    SetItemLoop { item: Uuid, looped: bool },

    /// Recado do técnico que aparece só nos retornos.
    StageMessage { text: String },
    ClearStageMessage,
    PreachStart,
    PreachPause,
    PreachReset,
    /// Meta da pregação em minutos (0 = sem meta).
    SetPreachGoal { minutes: u32 },
    /// Zera o relógio do culto, o cronômetro e as estatísticas.
    ResetServiceClock,
}

/// Relógio em ms desde 1970 (para sincronizar vídeo).
pub fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

const SERVICE_KEY: &str = "service.current";
const WALLPAPER_KEY: &str = "output.wallpaper";

pub struct Engine {
    db: Mutex<Db>,
    tx: watch::Sender<LiveState>,
}

impl Engine {
    pub fn new(db: Db) -> Arc<Self> {
        let mut state = LiveState::default();
        if let Ok(Some(json)) = db.setting(SERVICE_KEY) {
            match serde_json::from_str::<Service>(&json) {
                Ok(service) => state.service = service,
                Err(e) => tracing::warn!("ordem do culto salva inválida: {e}"),
            }
        }
        if let Some(w) = db.setting(WALLPAPER_KEY).ok().flatten().and_then(|j| serde_json::from_str(&j).ok()) {
            state.wallpaper = w;
        }
        let (tx, _) = watch::channel(state);
        Arc::new(Self { db: Mutex::new(db), tx })
    }

    pub fn db(&self) -> MutexGuard<'_, Db> {
        self.db.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn snapshot(&self) -> LiveState {
        self.tx.borrow().clone()
    }

    pub fn subscribe(&self) -> watch::Receiver<LiveState> {
        self.tx.subscribe()
    }

    pub fn apply(&self, cmd: Command) -> Result<()> {
        // Itens que precisam do banco são montados antes de travar o estado.
        let new_item = match &cmd {
            Command::AddSong { song_id } | Command::RefreshSong { song_id } => Some(self.song_item(*song_id)?),
            Command::AddBible { reference, version } => Some(self.bible_item(reference, version)?),
            Command::AddText { title, text } => Some(ServiceItem {
                id: Uuid::new_v4(),
                kind: ItemKind::Text,
                title: title.clone(),
                subtitle: String::new(),
                source: None,
                slides: song::to_slides(text, song::DEFAULT_MAX_LINES),
                media: None,
            }),
            Command::AddMedia { media_id } | Command::SetMediaLayer { media_id, .. } => Some(self.media_item(*media_id)?),
            _ => None,
        };

        // Só o papel de parede precisa ser salvo depois de aplicado.
        let wallpaper_to_save = match &cmd {
            Command::SetWallpaper { wallpaper } => Some(wallpaper.clone()),
            _ => None,
        };
        let mut result = Ok(());
        let mut service_changed = false;
        self.tx.send_modify(|s| {
            let before = s.service.clone();
            result = apply_to_state(s, cmd, new_item);
            if result.is_ok() {
                resolve_slides(s);
                track_worship(s, now_ms());
                s.revision += 1;
                service_changed = s.service != before;
            }
        });
        if service_changed {
            self.persist_service();
        }
        if let (Ok(()), Some(wallpaper)) = (&result, &wallpaper_to_save) {
            if let Ok(json) = serde_json::to_string(wallpaper) {
                if let Err(e) = self.db().set_setting(WALLPAPER_KEY, &json) {
                    tracing::warn!("não consegui salvar o papel de parede: {e}");
                }
            }
        }
        result
    }

    /// Câmeras conectadas agora (chamado pelo servidor de rede). Se a câmera
    /// no ar desconectar, ela sai do ar.
    pub fn set_cameras(&self, cameras: Vec<Camera>) {
        self.tx.send_modify(|s| {
            if s.live_camera.as_ref().is_some_and(|id| !cameras.iter().any(|c| &c.id == id)) {
                s.live_camera = None;
            }
            s.cameras = cameras;
            s.revision += 1;
        });
    }

    fn persist_service(&self) {
        let json = serde_json::to_string(&self.tx.borrow().service);
        match json {
            Ok(json) => {
                if let Err(e) = self.db().set_setting(SERVICE_KEY, &json) {
                    tracing::warn!("não consegui salvar a ordem do culto: {e}");
                }
            }
            Err(e) => tracing::warn!("{e}"),
        }
    }

    fn song_item(&self, id: i64) -> Result<ServiceItem> {
        let s = self.db().get_song(id)?;
        let slides = song::to_slides(&s.lyrics, song::DEFAULT_MAX_LINES);
        let subtitle = [s.artist.as_str(), &format!("{} slides", slides.len())]
            .iter()
            .filter(|x| !x.is_empty())
            .cloned()
            .collect::<Vec<_>>()
            .join(" · ");
        Ok(ServiceItem {
            id: Uuid::new_v4(),
            kind: ItemKind::Song,
            title: s.title,
            subtitle,
            source: Some(id.to_string()),
            slides,
            media: None,
        })
    }

    fn media_item(&self, id: i64) -> Result<ServiceItem> {
        let m = self.db().get_media(id)?;
        let (kind, label) = match m.kind {
            MediaKind::Image => (ItemKind::Image, "Imagem"),
            MediaKind::Video => (ItemKind::Video, "Vídeo"),
            MediaKind::Audio => (ItemKind::Audio, "Música"),
        };
        let subtitle = match m.kind {
            MediaKind::Image if m.width > 0 => format!("Imagem · {}×{}", m.width, m.height),
            MediaKind::Image => "Imagem".into(),
            MediaKind::Video => format!("Vídeo · {}", fmt_duration(m.duration_ms)),
            MediaKind::Audio => format!("Áudio · {}", fmt_duration(m.duration_ms)),
        };
        Ok(ServiceItem {
            id: Uuid::new_v4(),
            kind,
            title: m.name.clone(),
            subtitle,
            source: Some(m.id.to_string()),
            slides: vec![Slide { label: label.into(), text: String::new(), footer: None }],
            media: Some(MediaRef {
                id: m.id,
                kind: m.kind,
                file: m.file,
                thumb: m.thumb,
                looped: m.looped,
                duration_ms: m.duration_ms,
                name: m.name,
            }),
        })
    }

    fn bible_item(&self, input: &str, version: &str) -> Result<ServiceItem> {
        let r = reference::parse(input)?;
        let verses = self.db().verses(version, &r)?;
        if verses.is_empty() {
            return Err(Error::NotFound(format!("{} ({version})", r.display())));
        }
        let version = version.to_uppercase();
        let book = r.book_name().to_uppercase();
        let slides = verses
            .iter()
            .map(|v| Slide {
                label: format!("{}:{}", v.chapter, v.verse),
                text: v.text.clone(),
                footer: Some(format!("{book} {}:{} · {version}", v.chapter, v.verse)),
            })
            .collect::<Vec<_>>();
        let shown = Reference { verse_start: Some(verses[0].verse), verse_end: Some(verses.last().unwrap().verse), ..r };
        Ok(ServiceItem {
            id: Uuid::new_v4(),
            kind: ItemKind::Bible,
            title: shown.display(),
            subtitle: format!("{version} · {} versículos", slides.len()),
            source: Some(format!("{}|{version}", shown.display())),
            slides,
            media: None,
        })
    }
}

/// 75000 → "1:15".
pub fn fmt_duration(ms: u64) -> String {
    let s = ms / 1000;
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
    } else {
        format!("{}:{:02}", s / 60, s % 60)
    }
}

fn find(s: &LiveState, item: Uuid) -> Result<usize> {
    s.service
        .items
        .iter()
        .position(|i| i.id == item)
        .ok_or_else(|| Error::NotFound("item do culto".into()))
}

fn check_slide(s: &LiveState, idx: usize, slide: usize) -> Result<()> {
    if slide < s.service.items[idx].slides.len() {
        Ok(())
    } else {
        Err(Error::NotFound(format!("slide {}", slide + 1)))
    }
}

fn go_live(s: &mut LiveState, idx: usize, slide: usize) {
    count_stats(s, idx, slide);
    let (id, kind, media, len) = {
        let item = &s.service.items[idx];
        (item.id, item.kind, item.media.clone(), item.slides.len())
    };
    let next_item = s.service.items.get(idx + 1).map(|n| Cursor { item: n.id, slide: 0 });
    match (media, kind) {
        // Nível 1: foto/vídeo. Tira o texto anterior (senão a letra da música
        // de antes ficaria por cima do vídeo de avisos).
        (Some(m), ItemKind::Image | ItemKind::Video) => {
            // Vídeo com som e música não tocam juntos: o mais novo vale.
            if m.kind == MediaKind::Video {
                stop_audio(s);
            }
            s.playback =
                Playback { playing: m.kind == MediaKind::Video, position_ms: 0, at_ms: now_ms(), muted: false, ..s.playback };
            s.live_media = Some(m);
            s.live_media_item = Some(id);
            s.live_camera = None;
            s.live = None;
            s.preview = next_item;
        }
        // Música: só som, o telão não muda.
        (Some(m), ItemKind::Audio) => {
            silence_video(s);
            s.live_audio = Some(m);
            s.live_audio_item = Some(id);
            s.audio_playback = Playback { playing: true, position_ms: 0, at_ms: now_ms(), ..s.audio_playback };
            s.preview = next_item;
            return;
        }
        // Nível 2: texto (Bíblia, letra, texto) por cima da mídia.
        _ => {
            drop_service_media(s);
            // A câmera é como um vídeo do culto: o mais novo vale.
            s.live_camera = None;
            s.live = Some(Cursor { item: id, slide });
            // A prévia anda junto: próximo slide do mesmo item.
            s.preview = (slide + 1 < len).then_some(Cursor { item: id, slide: slide + 1 });
        }
    }
    if s.mode != OutputMode::Black {
        s.mode = OutputMode::Normal;
    }
}

/// Texto entrando no ar: a foto ou o vídeo do culto sai (senão um vídeo que
/// já tinha passado voltaria a aparecer). Fundo em loop ou da biblioteca fica.
fn drop_service_media(s: &mut LiveState) {
    if s.live_media_item.is_some() && !s.live_media.as_ref().is_some_and(|m| m.looped) {
        s.live_media = None;
        s.live_media_item = None;
    }
}

/// Música vai tocar: vídeo com som sai do ar (fundo em loop só fica mudo).
fn silence_video(s: &mut LiveState) {
    let Some(m) = &s.live_media else { return };
    if m.kind != MediaKind::Video || s.playback.muted {
        return;
    }
    if m.looped {
        s.playback.muted = true;
    } else {
        s.live_media = None;
        s.live_media_item = None;
    }
}

fn stop_audio(s: &mut LiveState) {
    s.live_audio = None;
    s.live_audio_item = None;
}

/// Um começou a tocar com som: o outro pausa.
fn pause_other(s: &mut LiveState, audio: bool) {
    let video_sound = s.live_media.as_ref().is_some_and(|m| m.kind == MediaKind::Video) && !s.playback.muted;
    if audio && video_sound {
        silence_video(s);
    } else if !audio && video_sound && s.audio_playback.playing {
        let now = now_ms();
        let p = &mut s.audio_playback;
        p.position_ms = p.position_at(now);
        p.at_ms = now;
        p.playing = false;
    }
}

/// Estatísticas do culto e início do relógio, antes de pôr algo no ar.
fn count_stats(s: &mut LiveState, idx: usize, slide: usize) {
    let item = &s.service.items[idx];
    let st = &mut s.stage;
    st.service_started_ms.get_or_insert_with(now_ms);
    let prev = s.live;
    match item.kind {
        ItemKind::Video => st.stats.videos += 1,
        ItemKind::Image | ItemKind::Audio => {}
        kind => {
            if prev != Some(Cursor { item: item.id, slide }) {
                st.stats.slides += 1;
                if kind == ItemKind::Bible {
                    st.stats.verses += 1;
                }
            }
            if kind == ItemKind::Song && prev.map(|c| c.item) != Some(item.id) {
                st.stats.songs += 1;
            }
        }
    }
}

/// Soma o tempo com letra de música no ar (louvor).
fn track_worship(s: &mut LiveState, now: u64) {
    let singing = s
        .live
        .and_then(|c| s.service.items.iter().find(|i| i.id == c.item))
        .is_some_and(|i| i.kind == ItemKind::Song);
    let st = &mut s.stage.stats;
    match (singing, st.worship_since) {
        (true, None) => st.worship_since = Some(now),
        (false, Some(t)) => {
            st.worship_ms += now.saturating_sub(t);
            st.worship_since = None;
        }
        _ => {}
    }
}

fn pb(s: &mut LiveState, audio: bool) -> &mut Playback {
    if audio {
        &mut s.audio_playback
    } else {
        &mut s.playback
    }
}

fn apply_to_state(s: &mut LiveState, cmd: Command, new_item: Option<ServiceItem>) -> Result<()> {
    match cmd {
        Command::AddSong { .. } | Command::AddBible { .. } | Command::AddText { .. } | Command::AddMedia { .. } => {
            s.service.items.push(new_item.expect("item montado antes"));
        }
        Command::RefreshSong { song_id } => {
            let fresh = new_item.expect("item montado antes");
            let src = song_id.to_string();
            for it in s.service.items.iter_mut().filter(|i| i.kind == ItemKind::Song && i.source.as_deref() == Some(&src)) {
                it.title = fresh.title.clone();
                it.subtitle = fresh.subtitle.clone();
                it.slides = fresh.slides.clone();
            }
        }
        Command::RemoveItem { item } => {
            let idx = find(s, item)?;
            s.service.items.remove(idx);
        }
        Command::MoveItem { item, to } => {
            let idx = find(s, item)?;
            let it = s.service.items.remove(idx);
            let to = to.min(s.service.items.len());
            s.service.items.insert(to, it);
        }
        Command::ClearService => {
            s.service.items.clear();
            s.live = None;
            s.preview = None;
            s.live_media = None;
            s.live_media_item = None;
            s.live_audio = None;
            s.live_audio_item = None;
            s.live_camera = None;
        }
        Command::SetServiceName { name } => s.service.name = name,

        Command::Preview { item, slide } => {
            let idx = find(s, item)?;
            check_slide(s, idx, slide)?;
            s.preview = Some(Cursor { item, slide });
        }
        Command::GoLive { item, slide } => {
            let idx = find(s, item)?;
            check_slide(s, idx, slide)?;
            go_live(s, idx, slide);
        }
        Command::PreviewToLive => {
            if let Some(p) = s.preview {
                let idx = find(s, p.item)?;
                go_live(s, idx, p.slide);
            }
        }
        Command::Next => step(s, true)?,
        Command::Prev => step(s, false)?,

        Command::SetMode { mode } => s.mode = mode,
        Command::ToggleMode { mode } => s.mode = if s.mode == mode { OutputMode::Normal } else { mode },
        Command::SetMediaLayer { sound, .. } => {
            let it = new_item.expect("item montado antes");
            let m = it.media.expect("mídia");
            if m.kind == MediaKind::Audio {
                silence_video(s);
                s.live_audio = Some(m);
                s.live_audio_item = None;
                s.audio_playback = Playback { playing: true, position_ms: 0, at_ms: now_ms(), ..s.audio_playback };
            } else {
                // Fundo direto da biblioteca entra sem som (dá para ligar nos controles).
                s.playback =
                    Playback { playing: m.kind == MediaKind::Video, position_ms: 0, at_ms: now_ms(), muted: !sound, ..s.playback };
                if sound && m.kind == MediaKind::Video {
                    pause_other(s, false);
                }
                s.live_media = Some(m);
                s.live_media_item = None;
                s.live_camera = None;
                if s.mode == OutputMode::Background {
                    s.mode = OutputMode::Normal;
                }
            }
        }
        Command::SetWallpaper { wallpaper } => s.wallpaper = wallpaper,
        Command::ClearText => s.live = None,
        Command::ClearMedia => {
            s.live_media = None;
            s.live_media_item = None;
            s.live_camera = None;
        }
        Command::ShowCamera { id } => {
            if !s.cameras.iter().any(|c| c.id == id) {
                return Err(Error::NotFound("câmera (o celular desconectou?)".into()));
            }
            drop_service_media(s);
            s.live = None;
            s.live_camera = Some(id);
            if s.mode != OutputMode::Black {
                s.mode = OutputMode::Normal;
            }
        }
        Command::HideCamera => s.live_camera = None,
        Command::SetScene { layout, camera } => {
            let camera = camera.or_else(|| s.scene.camera.clone()).or_else(|| s.cameras.first().map(|c| c.id.clone()));
            s.scene = Scene { layout, camera };
        }
        Command::StopAudio => stop_audio(s),
        Command::ClearLive => {
            s.live = None;
            s.live_media = None;
            s.live_media_item = None;
            s.live_camera = None;
            if s.mode != OutputMode::Black {
                s.mode = OutputMode::Normal;
            }
        }
        Command::SetTransition { transition, ms } => {
            s.transition = transition;
            s.transition_ms = ms.min(5000);
        }
        Command::ShowAlert { text } => {
            let text = text.trim().to_string();
            if !text.is_empty() {
                s.stage.stats.alerts += 1;
            }
            s.alert = (!text.is_empty()).then_some(Alert { text });
        }
        Command::HideAlert => s.alert = None,

        Command::MediaPlay { audio } => {
            pause_other(s, audio);
            let p = pb(s, audio);
            if !p.playing {
                p.playing = true;
                p.at_ms = now_ms();
            }
        }
        Command::MediaPause { audio } => {
            let p = pb(s, audio);
            let now = now_ms();
            p.position_ms = p.position_at(now);
            p.at_ms = now;
            p.playing = false;
        }
        Command::MediaSeek { ms, audio } => {
            let p = pb(s, audio);
            p.position_ms = ms;
            p.at_ms = now_ms();
        }
        Command::MediaVolume { volume, audio } => pb(s, audio).volume = volume.min(100),
        Command::MediaMute { muted, audio } => {
            pb(s, audio).muted = muted;
            if !muted && !audio {
                pause_other(s, false);
            }
        }
        Command::SetItemLoop { item, looped } => {
            let idx = find(s, item)?;
            if let Some(m) = s.service.items[idx].media.as_mut() {
                m.looped = looped;
            }
            for (cur, m) in [(s.live_media_item, &mut s.live_media), (s.live_audio_item, &mut s.live_audio)] {
                if cur == Some(item) {
                    if let Some(m) = m.as_mut() {
                        m.looped = looped;
                    }
                }
            }
        }

        Command::StageMessage { text } => {
            let text = text.trim().to_string();
            s.stage.message = (!text.is_empty()).then(|| StageMessage { text, at_ms: now_ms() });
        }
        Command::ClearStageMessage => s.stage.message = None,
        Command::PreachStart => {
            s.stage.preach.start(now_ms());
            s.stage.service_started_ms.get_or_insert_with(now_ms);
        }
        Command::PreachPause => s.stage.preach.pause(now_ms()),
        Command::PreachReset => s.stage.preach.reset(now_ms()),
        Command::SetPreachGoal { minutes } => s.stage.preach.goal_ms = u64::from(minutes.min(600)) * 60_000,
        Command::ResetServiceClock => {
            let goal = s.stage.preach.goal_ms;
            s.stage = Stage::default();
            s.stage.preach.goal_ms = goal;
        }
    }
    Ok(())
}

fn step(s: &mut LiveState, forward: bool) -> Result<()> {
    match s.live {
        Some(c) => {
            let idx = find(s, c.item)?;
            let len = s.service.items[idx].slides.len();
            let slide = if forward { (c.slide + 1).min(len.saturating_sub(1)) } else { c.slide.saturating_sub(1) };
            go_live(s, idx, slide);
        }
        // Nada no ar: "próximo" põe no ar o que está na prévia.
        None if forward => {
            if let Some(p) = s.preview {
                let idx = find(s, p.item)?;
                go_live(s, idx, p.slide);
            }
        }
        None => {}
    }
    Ok(())
}

/// Mantém cursores válidos e preenche os slides resolvidos.
fn resolve_slides(s: &mut LiveState) {
    let lookup = |c: Option<Cursor>, s: &LiveState| -> Option<(Cursor, Slide)> {
        let c = c?;
        let item = s.service.items.iter().find(|i| i.id == c.item)?;
        let slide = item.slides.get(c.slide)?.clone();
        Some((c, slide))
    };
    let media = |c: Option<Cursor>, s: &LiveState| -> Option<MediaRef> {
        s.service.items.iter().find(|i| Some(i.id) == c.map(|c| c.item))?.media.clone()
    };
    match lookup(s.live, s) {
        Some((_, slide)) => s.live_slide = Some(slide),
        None => {
            s.live = None;
            s.live_slide = None;
        }
    }
    if s.live_media.is_none() {
        s.playback.playing = false;
    }
    if s.live_audio.is_none() {
        s.audio_playback.playing = false;
    }
    match lookup(s.preview, s) {
        Some((_, slide)) => s.preview_slide = Some(slide),
        None => {
            s.preview = None;
            s.preview_slide = None;
        }
    }
    s.preview_media = media(s.preview, s);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn engine_with_song() -> (Arc<Engine>, Uuid) {
        let db = Db::open_in_memory().unwrap();
        let id = db
            .save_song(&Song { title: "Exemplo".into(), lyrics: "[V1]\na\n\nb\n\nc".into(), ..Default::default() })
            .unwrap();
        let e = Engine::new(db);
        e.apply(Command::AddSong { song_id: id }).unwrap();
        let item = e.snapshot().service.items[0].id;
        (e, item)
    }

    #[test]
    fn live_navigation_and_preview_follow() {
        let (e, item) = engine_with_song();
        e.apply(Command::GoLive { item, slide: 0 }).unwrap();
        let s = e.snapshot();
        assert_eq!(s.live_slide.unwrap().text, "a");
        assert_eq!(s.preview_slide.unwrap().text, "b");

        e.apply(Command::Next).unwrap();
        e.apply(Command::Next).unwrap();
        e.apply(Command::Next).unwrap(); // para no último
        let s = e.snapshot();
        assert_eq!(s.live_slide.unwrap().text, "c");
        assert!(s.preview.is_none());

        e.apply(Command::Prev).unwrap();
        assert_eq!(e.snapshot().live_slide.unwrap().text, "b");
    }

    #[test]
    fn modes_toggle_and_go_live_resets() {
        let (e, item) = engine_with_song();
        e.apply(Command::ToggleMode { mode: OutputMode::Clear }).unwrap();
        assert_eq!(e.snapshot().mode, OutputMode::Clear);
        e.apply(Command::GoLive { item, slide: 1 }).unwrap();
        assert_eq!(e.snapshot().mode, OutputMode::Normal);
        e.apply(Command::ToggleMode { mode: OutputMode::Black }).unwrap();
        e.apply(Command::ToggleMode { mode: OutputMode::Black }).unwrap();
        assert_eq!(e.snapshot().mode, OutputMode::Normal);
    }

    #[test]
    fn removing_live_item_clears_live() {
        let (e, item) = engine_with_song();
        e.apply(Command::GoLive { item, slide: 0 }).unwrap();
        e.apply(Command::RemoveItem { item }).unwrap();
        let s = e.snapshot();
        assert!(s.live.is_none() && s.live_slide.is_none());
    }

    #[test]
    fn invalid_slide_is_rejected_without_changing_state() {
        let (e, item) = engine_with_song();
        let rev = e.snapshot().revision;
        assert!(e.apply(Command::GoLive { item, slide: 99 }).is_err());
        assert_eq!(e.snapshot().revision, rev);
    }

    #[test]
    fn service_survives_restart() {
        let dir = std::env::temp_dir().join(format!("lumen-test-{}", Uuid::new_v4()));
        let path = dir.join("lumen.db");
        {
            let db = Db::open(&path).unwrap();
            db.save_song(&Song { title: "X".into(), lyrics: "a".into(), ..Default::default() }).unwrap();
            let e = Engine::new(db);
            e.apply(Command::AddSong { song_id: 1 }).unwrap();
        }
        let e = Engine::new(Db::open(&path).unwrap());
        assert_eq!(e.snapshot().service.items.len(), 1);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn commands_are_plain_json() {
        let c: Command = serde_json::from_str(r#"{"type":"toggle_mode","mode":"black"}"#).unwrap();
        assert_eq!(c, Command::ToggleMode { mode: OutputMode::Black });
    }

    #[test]
    fn video_goes_live_playing_and_pauses_in_place() {
        let (e, song_item) = engine_with_song();
        let id = {
            let db = e.db();
            let m = db.add_media(MediaKind::Video, "Abertura", "v.mp4", 1, false).unwrap();
            db.set_media_info(m.id, &crate::media::MediaInfo { width: 1920, height: 1080, duration_ms: 75_000 }).unwrap();
            m.id
        };
        e.apply(Command::AddMedia { media_id: id }).unwrap();
        let item = e.snapshot().service.items[1].clone();
        assert_eq!(item.kind, ItemKind::Video);
        assert_eq!(item.subtitle, "Vídeo · 1:15");

        e.apply(Command::GoLive { item: item.id, slide: 0 }).unwrap();
        let s = e.snapshot();
        assert_eq!(s.live_media.as_ref().unwrap().file, "v.mp4");
        assert!(s.playback.playing);

        e.apply(Command::MediaSeek { ms: 30_000, audio: false }).unwrap();
        e.apply(Command::MediaPause { audio: false }).unwrap();
        let p = e.snapshot().playback;
        assert!(!p.playing);
        assert!(p.position_ms >= 30_000 && p.position_ms < 31_000);
        assert_eq!(p.position_at(now_ms() + 10_000), p.position_ms, "pausado não anda");

        e.apply(Command::SetItemLoop { item: item.id, looped: true }).unwrap();
        assert!(e.snapshot().live_media.unwrap().looped);

        // Texto entra POR CIMA: o vídeo continua no nível 1.
        e.apply(Command::MediaPlay { audio: false }).unwrap();
        e.apply(Command::GoLive { item: song_item, slide: 0 }).unwrap();
        let s = e.snapshot();
        assert!(s.live_media.is_some() && s.playback.playing);
        assert_eq!(s.live_slide.unwrap().text, "a");

        // Foto/vídeo entrando tira o texto anterior.
        e.apply(Command::GoLive { item: item.id, slide: 0 }).unwrap();
        assert!(e.snapshot().live.is_none());

        e.apply(Command::ClearMedia).unwrap();
        let s = e.snapshot();
        assert!(s.live_media.is_none() && !s.playback.playing);
    }

    #[test]
    fn audio_plays_without_touching_the_screen_and_layers_clear_separately() {
        let (e, song) = engine_with_song();
        let (audio, bg) = {
            let db = e.db();
            let a = db.add_media(MediaKind::Audio, "Hino", "h.mp3", 1, false).unwrap();
            let b = db.add_media(MediaKind::Video, "Ondas", "o.mp4", 1, true).unwrap();
            (a.id, b.id)
        };
        // Fundo em loop direto da biblioteca (nível 1) + letra por cima (nível 2).
        e.apply(Command::SetMediaLayer { media_id: bg, sound: false }).unwrap();
        e.apply(Command::GoLive { item: song, slide: 1 }).unwrap();
        let s = e.snapshot();
        assert!(s.live_media.as_ref().unwrap().looped);
        assert_eq!(s.live_slide.as_ref().unwrap().text, "b");

        // Música: toca, e o telão continua igual.
        e.apply(Command::AddMedia { media_id: audio }).unwrap();
        let a_item = e.snapshot().service.items[1].id;
        e.apply(Command::GoLive { item: a_item, slide: 0 }).unwrap();
        let s2 = e.snapshot();
        assert_eq!(s2.live_audio.as_ref().unwrap().file, "h.mp3");
        assert!(s2.audio_playback.playing);
        assert_eq!(s2.live, s.live);
        assert_eq!(s2.live_media, s.live_media);

        e.apply(Command::MediaPause { audio: true }).unwrap();
        let s3 = e.snapshot();
        assert!(!s3.audio_playback.playing && s3.playback.playing, "pausar a música não pausa o vídeo");

        e.apply(Command::ClearText).unwrap();
        let s4 = e.snapshot();
        assert!(s4.live.is_none() && s4.live_media.is_some());
        e.apply(Command::StopAudio).unwrap();
        assert!(e.snapshot().live_audio.is_none());
        e.apply(Command::ClearLive).unwrap();
        assert!(e.snapshot().live_media.is_none());
    }

    #[test]
    fn text_drops_service_video_and_video_and_music_never_play_together() {
        let (e, song) = engine_with_song();
        let (vid, aud) = {
            let db = e.db();
            let v = db.add_media(MediaKind::Video, "Avisos", "v.mp4", 1, false).unwrap();
            let a = db.add_media(MediaKind::Audio, "Hino", "h.mp3", 1, false).unwrap();
            (v.id, a.id)
        };
        e.apply(Command::AddMedia { media_id: vid }).unwrap();
        e.apply(Command::AddMedia { media_id: aud }).unwrap();
        let items = e.snapshot().service.items;
        let (v_item, a_item) = (items[1].id, items[2].id);

        // Vídeo do culto (sem repetir) sai quando o texto entra.
        e.apply(Command::GoLive { item: v_item, slide: 0 }).unwrap();
        e.apply(Command::GoLive { item: song, slide: 0 }).unwrap();
        let s = e.snapshot();
        assert!(s.live_media.is_none() && !s.playback.playing, "vídeo antigo não pode voltar a tocar");

        // Música começa: vídeo com som sai.
        e.apply(Command::GoLive { item: v_item, slide: 0 }).unwrap();
        e.apply(Command::GoLive { item: a_item, slide: 0 }).unwrap();
        let s = e.snapshot();
        assert!(s.live_media.is_none() && s.audio_playback.playing);

        // Vídeo começa: a música para.
        e.apply(Command::GoLive { item: v_item, slide: 0 }).unwrap();
        assert!(e.snapshot().live_audio.is_none());

        // Fundo mudo em loop + música: os dois ficam.
        let bg = e.db().add_media(MediaKind::Video, "Ondas", "o.mp4", 1, true).unwrap().id;
        e.apply(Command::SetMediaLayer { media_id: bg, sound: false }).unwrap();
        e.apply(Command::GoLive { item: a_item, slide: 0 }).unwrap();
        let s = e.snapshot();
        assert!(s.live_media.is_some() && s.audio_playback.playing);

        // Ligar o som do fundo pausa a música; tocar a música deixa o fundo mudo.
        e.apply(Command::MediaMute { muted: false, audio: false }).unwrap();
        assert!(!e.snapshot().audio_playback.playing);
        e.apply(Command::MediaPlay { audio: true }).unwrap();
        let s = e.snapshot();
        assert!(s.audio_playback.playing && s.playback.muted && s.live_media.is_some());

        // Vídeo do celular projetado com som: entra tocando e pausa a música.
        e.apply(Command::SetMediaLayer { media_id: bg, sound: true }).unwrap();
        let s = e.snapshot();
        assert!(s.playback.playing && !s.playback.muted && !s.audio_playback.playing);
    }

    #[test]
    fn wallpaper_is_saved_and_clear_live_goes_back_to_it() {
        let db = Db::open_in_memory().unwrap();
        let id = db.save_song(&Song { title: "x".into(), lyrics: "a".into(), ..Default::default() }).unwrap();
        let e = Engine::new(db);
        let wp = Background::Image { file: "logo.png".into() };
        e.apply(Command::SetWallpaper { wallpaper: wp.clone() }).unwrap();
        assert_eq!(e.db().setting(WALLPAPER_KEY).unwrap().as_deref(), Some(r#"{"type":"image","file":"logo.png"}"#));

        e.apply(Command::AddSong { song_id: id }).unwrap();
        let item = e.snapshot().service.items[0].id;
        e.apply(Command::GoLive { item, slide: 0 }).unwrap();
        e.apply(Command::ClearLive).unwrap();
        let s = e.snapshot();
        assert!(s.live.is_none() && s.live_slide.is_none());
        assert_eq!(s.wallpaper, wp);
    }

    #[test]
    fn stage_stats_message_and_preach_timer() {
        let (e, item) = engine_with_song();
        assert!(e.snapshot().stage.service_started_ms.is_none());
        e.apply(Command::GoLive { item, slide: 0 }).unwrap();
        e.apply(Command::Next).unwrap();
        e.apply(Command::Next).unwrap();
        e.apply(Command::Next).unwrap(); // último slide: não conta de novo
        e.apply(Command::ShowAlert { text: "Carro".into() }).unwrap();
        let s = e.snapshot();
        assert!(s.stage.service_started_ms.is_some());
        assert_eq!((s.stage.stats.slides, s.stage.stats.songs, s.stage.stats.alerts), (3, 1, 1));
        assert!(s.stage.stats.worship_since.is_some());

        e.apply(Command::ClearText).unwrap();
        assert!(e.snapshot().stage.stats.worship_since.is_none());

        e.apply(Command::StageMessage { text: "  5 min  ".into() }).unwrap();
        assert_eq!(e.snapshot().stage.message.unwrap().text, "5 min");
        e.apply(Command::ClearStageMessage).unwrap();
        assert!(e.snapshot().stage.message.is_none());

        e.apply(Command::SetPreachGoal { minutes: 30 }).unwrap();
        e.apply(Command::PreachStart).unwrap();
        assert!(e.snapshot().stage.preach.running);
        e.apply(Command::ResetServiceClock).unwrap();
        let s = e.snapshot();
        assert_eq!(s.stage.stats.slides, 0);
        assert!(!s.stage.preach.running);
        assert_eq!(s.stage.preach.goal_ms, 30 * 60_000);
    }

    #[test]
    fn phone_camera_goes_live_and_leaves_when_disconnected() {
        let (e, item) = engine_with_song();
        assert!(e.apply(Command::ShowCamera { id: "cel".into() }).is_err());
        e.set_cameras(vec![Camera { id: "cel".into(), name: "Galaxy".into() }]);
        e.apply(Command::GoLive { item, slide: 0 }).unwrap();
        e.apply(Command::ShowCamera { id: "cel".into() }).unwrap();
        let s = e.snapshot();
        assert_eq!(s.live_camera.as_deref(), Some("cel"));
        assert!(s.live.is_none(), "a câmera tira o texto");

        e.apply(Command::GoLive { item, slide: 1 }).unwrap();
        assert!(e.snapshot().live_camera.is_none(), "o mais novo vale");

        e.apply(Command::ShowCamera { id: "cel".into() }).unwrap();
        e.set_cameras(vec![]);
        let s = e.snapshot();
        assert!(s.live_camera.is_none() && s.cameras.is_empty());
    }

    #[test]
    fn scene_keeps_or_picks_a_camera() {
        let (e, _) = engine_with_song();
        e.set_cameras(vec![Camera { id: "a".into(), name: "A".into() }, Camera { id: "b".into(), name: "B".into() }]);
        e.apply(Command::SetScene { layout: SceneLayout::CameraCaption, camera: None }).unwrap();
        assert_eq!(e.snapshot().scene.camera.as_deref(), Some("a"), "sem escolher, usa a primeira");
        e.apply(Command::SetScene { layout: SceneLayout::Pip, camera: Some("b".into()) }).unwrap();
        e.apply(Command::SetScene { layout: SceneLayout::Camera, camera: None }).unwrap();
        let s = e.snapshot();
        assert_eq!((s.scene.layout, s.scene.camera.as_deref()), (SceneLayout::Camera, Some("b")));
        // A câmera sumir não muda a cena (a saída mostra a projeção até ela voltar).
        e.set_cameras(vec![]);
        assert_eq!(e.snapshot().scene.camera.as_deref(), Some("b"));
        let json = serde_json::to_string(&e.snapshot().scene).unwrap();
        assert_eq!(json, r#"{"layout":"camera","camera":"b"}"#);
    }
}
