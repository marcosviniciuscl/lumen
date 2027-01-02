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
    /// `adhoc`: projetado na hora (sai do culto num dia novo); sem ele, "Adicionar ao culto". Se a
    /// música já está no culto como da hora, ela passa a ficar (não duplica).
    AddSong {
        song_id: i64,
        #[serde(default)]
        adhoc: bool,
    },
    AddBible { reference: String, version: String },
    /// Projeta a Bíblia na hora: o capítulo inteiro entra no culto (ou o que já está lá é
    /// reaproveitado) e o versículo pedido vai ao ar. Próximo segue para o versículo seguinte.
    /// `preview` = só deixa na prévia.
    ShowBible {
        reference: String,
        version: String,
        #[serde(default)]
        preview: bool,
    },
    AddText { title: String, text: String },
    /// Apresentação importada (PowerPoint/PDF): slides prontos, com imagem ou texto.
    AddPresentation { title: String, slides: Vec<Slide> },
    /// Apresentação da mídia no telão: entra no culto (ou a que já está lá é reaproveitada) e
    /// o slide vai ao ar (`preview` = só na prévia).
    ShowPresentation {
        id: i64,
        #[serde(default)]
        slide: usize,
        #[serde(default)]
        preview: bool,
    },
    /// Imagem ou vídeo da biblioteca.
    /// `adhoc` como em `AddSong`.
    AddMedia {
        media_id: i64,
        #[serde(default)]
        adhoc: bool,
    },
    /// Recarrega uma música do banco (depois de editar a letra).
    RefreshSong { song_id: i64 },
    /// Mudou o máximo de linhas dos versículos: divide de novo os que estão no culto.
    RefreshBible,
    /// Tom de uma música neste culto: a cifra dos slides muda para ele
    /// (vazio = volta ao tom original).
    SetSongKey { item: Uuid, key: String },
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
    /// Projeta, com som, uma mídia do celular que não entra na biblioteca (`remote`). O celular
    /// manda `source` como `:porta/caminho`; o servidor troca pelo nome registrado (vídeo e música,
    /// lidos de lá enquanto tocam) ou pelo da cópia que buscou (foto).
    ShowRemote {
        #[serde(default = "video_kind")]
        kind: MediaKind,
        source: String,
        name: String,
        #[serde(default)]
        duration_ms: u64,
    },
    /// Põe a câmera de um celular no nível 1 (tira a foto/vídeo do culto).
    ShowCamera { id: String },
    HideCamera,
    // ---- Cenas (saídas que seguem as cenas) ----
    /// Põe uma cena na prévia de uma saída.
    ScenePreview { output: String, scene: String },
    /// Manda uma cena direto ao ar (toque duplo), com a transição da saída.
    SceneProgram { output: String, scene: String },
    /// Prévia vai ao ar (e o que estava no ar vai para a prévia).
    SceneTake {
        output: String,
        /// Corte seco (sem transição).
        #[serde(default)]
        cut: bool,
    },
    SetSceneTransition { output: String, ms: u32 },
    /// Cria ou altera uma cena.
    SaveScene { scene: crate::scenes::SceneDef },
    DeleteScene { id: String },
    MoveScene { id: String, to: usize },
    /// Volta uma cena de modelo ao original.
    RestoreScene { id: String },
    /// Nome mostrado na camada "nome do pregador".
    SetSpeaker { name: String },
    /// Regra da aba Automações (troca a do mesmo conteúdo na mesma saída).
    SetSceneRule { rule: crate::scenes::Rule },
    /// Liga ou desliga "Usar cenas".
    UseScenes { on: bool },

    // ---- Interativos (contagem, quiz, sorteio) ----
    CountdownStart {
        seconds: u32,
        title: String,
        #[serde(default)]
        subtitle: String,
    },
    /// Soma (ou tira) segundos da contagem.
    CountdownAdd { seconds: i32 },
    /// Pausa ou continua a contagem.
    CountdownPause { paused: bool },
    QuizLoad { quiz: crate::interactive::QuizDef },
    QuizGoto { index: usize },
    QuizNext,
    QuizReveal,
    QuizRanking { on: bool },
    QuizVote { voter: String, name: String, option: u8 },
    /// Liga ou desliga o automático do quiz (mostra a resposta e passa sozinho).
    QuizAuto { on: bool },
    /// Quem está com a página do quiz aberta (o servidor manda quando muda).
    QuizPresence { online: std::collections::BTreeMap<String, String> },
    /// Passo do automático do quiz (`Engine::tick` manda quando é hora).
    QuizTick,
    RafflePick {
        #[serde(default)]
        pool: Vec<String>,
        #[serde(default = "yes")]
        remove: bool,
    },
    InteractiveShow { what: Option<crate::interactive::Showing> },
    /// Tira só o texto (nível 2).
    ClearText,
    /// Tira só a foto/vídeo (nível 1).
    ClearMedia,
    /// Para a música.
    StopAudio,
    /// O relógio (`Engine::tick`): o vídeo e a música que chegaram ao fim saem do ar. `hold`: o
    /// vídeo fica no último quadro (Configurações › Vídeos e imagens).
    MediaEnded {
        #[serde(default)]
        hold: bool,
    },
    /// Troca o papel de parede (fica salvo).
    SetWallpaper { wallpaper: Background },
    /// Tira tudo (texto, mídia, câmera e interativo): o telão volta ao papel de parede.
    ClearLive,
    SetTransition { transition: Transition, ms: u32 },
    /// Escolhe a versão da Bíblia (`LiveState::bible_version`) sem projetar nada.
    SetBibleVersion { version: String },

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
    /// Volume com que o item entra no ar (o que já está tocando não muda).
    SetItemVolume { item: Uuid, volume: Option<u8> },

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

    // ---- Aprovação da mídia dos celulares ----
    /// Pedido de um celular que só vai ao ar se o operador aprovar (o
    /// servidor cria quando "Projetar sem aprovação" está desligado).
    RequestApproval { device: String, label: String, command: Box<Command> },
    /// Aplica o pedido.
    ApprovePending { id: Uuid },
    RejectPending { id: Uuid },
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
const SCENES_KEY: &str = "scenes";
/// Última versão da Bíblia escolhida (`LiveState::bible_version`).
const BIBLE_VERSION_KEY: &str = "bible_version";
/// O que está no ar, para voltar depois de uma queda (`OnAir`, `Engine::recover`).
const ON_AIR_KEY: &str = "on_air";
/// Dia da última abertura do programa (`Engine::new_day`).
const SERVICE_DAY_KEY: &str = "service_day";
/// A contagem que zerou fica no telão por este tempo e sai sozinha (`Engine::tick`).
pub const COUNTDOWN_OFF_MS: u64 = 10_000;

/// De quanto em quanto tempo o programa chama `Engine::tick` (as contagens do quiz andam nesse passo).
pub const TICK_MS: u64 = 250;

pub struct Engine {
    db: Mutex<Db>,
    tx: watch::Sender<LiveState>,
    /// O que está no ar, como foi gravado da última vez (`save_on_air`): só grava quando muda.
    on_air_saved: Mutex<String>,
    /// Câmera que estava no telão antes da queda e ainda não voltou (`recover`, `set_cameras`).
    camera_back: Mutex<Option<String>>,
}

/// O que está no ar, gravado a cada mudança para voltar igual depois de uma queda
/// (`Engine::recover`). A ordem do culto, as cenas e o papel de parede já são gravados à parte.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct OnAir {
    live: Option<Cursor>,
    preview: Option<Cursor>,
    mode: OutputMode,
    live_media: Option<MediaRef>,
    live_media_item: Option<Uuid>,
    playback: Playback,
    live_audio: Option<MediaRef>,
    live_audio_item: Option<Uuid>,
    audio_playback: Playback,
    live_camera: Option<String>,
    buses: Vec<crate::scenes::Bus>,
    interactive: crate::interactive::Interactive,
    stack: Vec<Layer>,
}

impl OnAir {
    fn of(s: &LiveState) -> Self {
        Self {
            live: s.live,
            preview: s.preview,
            mode: s.mode,
            // O que veio direto do celular não volta: o endereço e a cópia somem com o programa.
            live_media: s.live_media.clone().filter(|m| !from_phone(&m.file)),
            live_media_item: s.live_media_item,
            playback: s.playback,
            live_audio: s.live_audio.clone().filter(|m| !from_phone(&m.file)),
            live_audio_item: s.live_audio_item,
            audio_playback: s.audio_playback,
            live_camera: s.live_camera.clone(),
            buses: s.buses.clone(),
            interactive: s.interactive.clone(),
            stack: s.stack.clone(),
        }
    }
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
        if let Some(set) = db.setting(SCENES_KEY).ok().flatten().and_then(|j| serde_json::from_str::<crate::scenes::SceneSet>(&j).ok()) {
            state.scene_set = set.sane();
        } else {
            // Nunca mexeu nas cenas, mas algum telão já as segue: continuam valendo.
            state.scene_set.on = crate::stage::load_outputs(&db).is_ok_and(|l| l.iter().any(|o| o.scenes));
        }
        state.bible_version = db.setting(BIBLE_VERSION_KEY).ok().flatten().unwrap_or_default();
        let (tx, _) = watch::channel(state);
        Arc::new(Self { db: Mutex::new(db), tx, on_air_saved: Mutex::new(String::new()), camera_back: Mutex::new(None) })
    }

    /// Abriu o programa: num dia diferente do da última abertura, o que entrou na hora
    /// (`ServiceItem::adhoc`) sai da ordem do culto; o montado com "Adicionar ao culto" fica.
    /// `today`: o dia no relógio local ("2026-12-24"). Devolve quantos itens saíram.
    pub fn new_day(&self, today: &str) -> usize {
        let last = self.db().setting(SERVICE_DAY_KEY).ok().flatten().unwrap_or_default();
        if last == today {
            return 0;
        }
        if let Err(e) = self.db().set_setting(SERVICE_DAY_KEY, today) {
            tracing::warn!("não consegui guardar o dia: {e}");
        }
        let mut removed = 0;
        self.tx.send_modify(|s| {
            let before = s.service.items.len();
            s.service.items.retain(|i| !i.adhoc);
            removed = before - s.service.items.len();
            if removed > 0 {
                let items = &s.service.items;
                let has = |c: &Option<Cursor>| c.filter(|c| items.iter().any(|i| i.id == c.item));
                (s.live, s.preview) = (has(&s.live), has(&s.preview));
                resolve_slides(s);
                s.revision += 1;
            }
        });
        if removed > 0 {
            tracing::info!("dia novo: {removed} itens que entraram na hora saíram do culto");
            self.persist_service();
        }
        removed
    }

    /// Grava o que está no ar (só se mudou desde a última vez). Chamado a cada comando; ao abrir
    /// normalmente, grava o telão vazio (uma queda logo depois não traz a reunião de ontem).
    pub fn save_on_air(&self) {
        let Ok(json) = serde_json::to_string(&OnAir::of(&self.tx.borrow())) else { return };
        let mut saved = self.on_air_saved.lock().unwrap_or_else(|e| e.into_inner());
        if *saved == json {
            return;
        }
        if let Err(e) = self.db().set_setting(ON_AIR_KEY, &json) {
            tracing::warn!("não consegui guardar o que está no ar: {e}");
            return;
        }
        *saved = json;
    }

    /// Depois de uma queda (o launcher reabriu, `crashed_ms` = quando caiu): volta o que estava no
    /// ar. Vídeo e música continuam do ponto em que estavam quando caiu; a câmera do telão volta
    /// quando reconectar. `false` se não havia nada guardado.
    pub fn recover(&self, crashed_ms: u64) -> bool {
        let Some(a) = self.db().setting(ON_AIR_KEY).ok().flatten().and_then(|j| serde_json::from_str::<OnAir>(&j).ok()) else {
            return false;
        };
        let now = now_ms();
        let resume = |p: Playback| if p.playing { Playback { position_ms: p.position_at(crashed_ms), at_ms: now, ..p } } else { p };
        let mut camera = None;
        self.tx.send_modify(|s| {
            let has = |c: &Option<Cursor>| c.filter(|c| s.service.items.iter().any(|i| i.id == c.item));
            s.live = has(&a.live);
            s.preview = has(&a.preview);
            s.mode = a.mode;
            s.live_media = a.live_media.clone();
            s.live_media_item = a.live_media_item;
            s.playback = resume(a.playback);
            s.live_audio = a.live_audio.clone();
            s.live_audio_item = a.live_audio_item;
            s.audio_playback = resume(a.audio_playback);
            match &a.live_camera {
                Some(id) if s.cameras.iter().any(|c| &c.id == id) => s.live_camera = Some(id.clone()),
                other => camera = other.clone(),
            }
            s.buses = a.buses.clone();
            s.interactive = a.interactive.clone();
            s.stack = a.stack.clone();
            resolve_slides(s);
            s.revision += 1;
        });
        *self.camera_back.lock().unwrap_or_else(|e| e.into_inner()) = camera;
        self.save_on_air();
        true
    }

    /// A mídia `id` trocou de arquivo (vídeo convertido, ou de volta ao original): o culto, o que
    /// está carregado e o papel de parede passam a usar o novo.
    pub fn media_file_changed(&self, id: i64, from: &str, to: &str) {
        let (mut service, mut wall) = (false, None);
        self.tx.send_if_modified(|s| {
            let mut changed = false;
            let items = s.service.items.iter_mut().filter_map(|i| i.media.as_mut());
            for m in items.filter(|m| m.id == id && m.file == from) {
                m.file = to.into();
                service = true;
            }
            for m in [&mut s.live_media, &mut s.preview_media, &mut s.live_audio].into_iter().flatten() {
                if m.id == id && m.file == from {
                    m.file = to.into();
                    changed = true;
                }
            }
            if let Background::Video { file, .. } = &mut s.wallpaper {
                if file == from {
                    *file = to.into();
                    wall = Some(s.wallpaper.clone());
                }
            }
            changed |= service || wall.is_some();
            if changed {
                s.revision += 1;
            }
            changed
        });
        if service {
            self.persist_service();
        }
        if let Some(json) = wall.and_then(|w| serde_json::to_string(&w).ok()) {
            if let Err(e) = self.db().set_setting(WALLPAPER_KEY, &json) {
                tracing::warn!("não consegui salvar o papel de parede: {e}");
            }
        }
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

    /// Automações que dependem do relógio; o programa chama a cada `TICK_MS`. A contagem que
    /// zerou sai do telão `COUNTDOWN_OFF_MS` depois (Configurações › Geral,
    /// `countdown_auto_off`), o quiz no automático mostra a resposta e passa para a próxima, e o
    /// vídeo e a música que acabaram saem do ar (senão seguiam "no telão" na janela e no celular).
    /// Devolve `true` se a contagem saiu do telão.
    pub fn tick(&self, now: u64) -> bool {
        self.wait_for_phone(now);
        self.phone_load(now);
        let (expired, quiz, (video, audio)) = {
            let s = self.tx.borrow();
            (s.interactive.countdown_expired(now, COUNTDOWN_OFF_MS), s.interactive.quiz_due(now), ended(&s, now))
        };
        if video || audio {
            let hold = video && crate::GeneralSettings::load(&self.db()).map(|g| g.video_end_hold).unwrap_or(false);
            if !hold || audio {
                if let Err(e) = self.apply(Command::MediaEnded { hold }) {
                    tracing::warn!("tirar a mídia que acabou falhou: {e}");
                }
            }
        }
        if quiz {
            if let Err(e) = self.apply(Command::QuizTick) {
                tracing::warn!("automático do quiz falhou: {e}");
            }
        }
        if !expired {
            return false;
        }
        let on = crate::GeneralSettings::load(&self.db()).map(|g| g.countdown_auto_off).unwrap_or(true);
        on && self.apply(Command::InteractiveShow { what: None }).is_ok()
    }

    /// A barra do que já chegou do celular e o "carregando" dos players.
    fn phone_load(&self, now: u64) {
        let waiting = crate::remote::wait(now);
        self.tx.send_if_modified(|s| {
            let now_on = [(&s.live_media, s.playback.at_ms), (&s.live_audio, s.audio_playback.at_ms)];
            let load: Vec<PhoneLoad> = now_on
                .into_iter()
                .filter_map(|(m, at)| {
                    let m = m.as_ref().filter(|m| m.kind != MediaKind::Image && crate::remote::is_remote(&m.file))?;
                    Some(PhoneLoad { file: m.file.clone(), loaded: crate::remote::loaded(&m.file), waiting: waiting.is_some_and(|w| w.at_ms == at) })
                })
                .collect();
            if load == s.phone_load {
                return false;
            }
            s.phone_load = load;
            s.revision += 1;
            true
        });
    }

    /// O vídeo que está no celular parou esperando o Wi-Fi: o relógio dele espera junto. Sem isso,
    /// o Lumen pularia o pedaço que não chegou e tiraria o vídeo do ar antes do fim.
    fn wait_for_phone(&self, now: u64) {
        let Some(w) = crate::remote::wait(now) else { return };
        self.tx.send_if_modified(|s| {
            // Pausou ou pulou depois do recado: vale o comando.
            let ours = |m: &Option<MediaRef>, pb: &Playback| {
                m.as_ref().is_some_and(|m| crate::remote::is_remote(&m.file)) && pb.playing && pb.at_ms == w.at_ms
            };
            if ours(&s.live_media, &s.playback) {
                s.playback = Playback { position_ms: w.position_ms, at_ms: now, ..s.playback };
            } else if ours(&s.live_audio, &s.audio_playback) {
                s.audio_playback = Playback { position_ms: w.position_ms, at_ms: now, ..s.audio_playback };
            } else {
                return false;
            }
            s.revision += 1;
            true
        });
    }

    /// Aplica um comando. No modo de depuração, cada comando vai ao registro
    /// (alvo `lumen::comando`) com o resultado, o tempo e como ficou o telão.
    pub fn apply(&self, cmd: Command) -> Result<()> {
        if !tracing::enabled!(target: "lumen::comando", tracing::Level::DEBUG) {
            return self.apply_inner(cmd);
        }
        let what = describe_command(&cmd);
        let t = std::time::Instant::now();
        let r = self.apply_inner(cmd);
        let ms = t.elapsed().as_secs_f64() * 1000.0;
        match &r {
            Ok(()) => tracing::debug!(target: "lumen::comando", "{what} → ok ({ms:.1} ms) · {}", summarize(&self.snapshot())),
            Err(e) => tracing::debug!(target: "lumen::comando", "{what} → ERRO ({ms:.1} ms): {e}"),
        }
        r
    }

    fn apply_inner(&self, cmd: Command) -> Result<()> {
        // Aprovado: sai da fila e o pedido é aplicado como se viesse agora.
        if let Command::ApprovePending { id } = &cmd {
            let p = self
                .snapshot()
                .pending
                .into_iter()
                .find(|p| p.id == *id)
                .ok_or_else(|| Error::NotFound("pedido (já foi resolvido?)".into()))?;
            self.tx.send_modify(|s| {
                s.pending.retain(|x| x.id != *id);
                s.revision += 1;
            });
            return self.apply(*p.command);
        }
        if cmd == Command::RefreshBible {
            self.refresh_bible();
            return Ok(());
        }
        // Bíblia pedida sem versão (celular, versão antiga): a última escolhida, ou a primeira instalada.
        let cmd = match cmd {
            Command::ShowBible { reference, version, preview } if version.trim().is_empty() => {
                Command::ShowBible { reference, version: self.default_bible_version(), preview }
            }
            Command::AddBible { reference, version } if version.trim().is_empty() => {
                Command::AddBible { reference, version: self.default_bible_version() }
            }
            c => c,
        };
        // Itens que precisam do banco são montados antes de travar o estado.
        // `at`: slide que vai ao ar quando o item é montado aqui (Bíblia).
        let mut at = 0;
        let new_item = match &cmd {
            Command::AddSong { song_id, .. } | Command::RefreshSong { song_id } => Some(self.song_item(*song_id)?),
            Command::SetSongKey { item, key } => {
                if !key.trim().is_empty() && crate::chords::key_root(key).is_none() {
                    return Err(Error::Invalid(format!("tom “{}” não existe (use C, D, F#, Bb, Em…)", key.trim())));
                }
                let snap = self.snapshot();
                let it = snap.service.items.iter().find(|i| i.id == *item).ok_or_else(|| Error::NotFound("item".into()))?;
                let id = it.source.as_deref().and_then(|s| s.parse().ok()).filter(|_| it.kind == ItemKind::Song);
                let id = id.ok_or_else(|| Error::Invalid("só músicas mudam de tom".into()))?;
                Some(self.song_item(id)?)
            }
            Command::AddBible { reference, version } => Some(self.bible_item(reference, version)?),
            Command::ShowBible { reference, version, .. } => {
                let r = reference::parse(reference)?;
                let chap = Reference { verse_start: None, verse_end: None, ..r };
                let item = self
                    .bible_chapter(version, r.book, r.chapter)?
                    .ok_or_else(|| Error::NotFound(format!("{} ({})", chap.display(), version.to_uppercase())))?;
                let label = format!("{}:{}", r.chapter, r.verse_start.unwrap_or(1));
                at = item
                    .slides
                    .iter()
                    .position(|sl| sl.label == label)
                    .ok_or_else(|| Error::NotFound(format!("{} ({})", r.display(), version.to_uppercase())))?;
                Some(item)
            }
            // Bíblia no último (ou primeiro) versículo do item: a leitura continua no vizinho.
            Command::Next | Command::Prev => {
                let forward = matches!(cmd, Command::Next);
                let snap = self.snapshot();
                let edge = snap.live.and_then(|c| {
                    let it = snap.service.items.iter().find(|i| i.id == c.item)?;
                    let end = if forward { c.slide + 1 >= it.slides.len() } else { c.slide == 0 };
                    (it.kind == ItemKind::Bible && end).then_some(it)
                });
                match edge.map(|it| (it.id, it.adhoc, self.bible_continue(it, forward))) {
                    Some((id, adhoc, Ok(Some((item, slide))))) => {
                        at = slide;
                        Some(ServiceItem { id, adhoc, ..item })
                    }
                    _ => None,
                }
            }
            Command::ShowPresentation { id, slide, .. } => {
                let p = self.db().get_presentation(*id)?;
                if p.slides.is_empty() {
                    return Err(Error::Invalid("a apresentação está sem slides".into()));
                }
                at = (*slide).min(p.slides.len() - 1);
                Some(ServiceItem {
                    id: Uuid::new_v4(),
                    adhoc: false,
                    kind: ItemKind::Presentation,
                    title: p.title,
                    subtitle: format!("{} slides", p.slides.len()),
                    source: Some(format!("presentation:{id}")),
                    slides: p.slides,
                    media: None,
                    song: None,
                })
            }
            Command::AddPresentation { title, slides } => Some(ServiceItem {
                id: Uuid::new_v4(),
                adhoc: false,
                kind: ItemKind::Presentation,
                title: title.trim().to_string(),
                subtitle: format!("{} slides", slides.len()),
                source: None,
                slides: slides.clone(),
                media: None,
                song: None,
            }),
            Command::AddText { title, text } => Some(ServiceItem {
                id: Uuid::new_v4(),
                adhoc: false,
                kind: ItemKind::Text,
                title: title.clone(),
                subtitle: String::new(),
                source: None,
                slides: song::text_slides(text, self.style().lines()),
                media: None,
                song: None,
            }),
            Command::AddMedia { media_id, .. } | Command::SetMediaLayer { media_id, .. } => Some(self.media_item(*media_id)?),
            _ => None,
        };

        // Só o papel de parede precisa ser salvo depois de aplicado.
        let wallpaper_to_save = match &cmd {
            Command::SetWallpaper { wallpaper } => Some(wallpaper.clone()),
            _ => None,
        };
        let mut result = Ok(());
        let mut service_changed = false;
        let mut scenes_changed = false;
        let mut version_changed = false;
        let raise = raise_of(&cmd);
        self.tx.send_modify(|s| {
            let before = s.clone();
            let raise = visual_air(&before, &cmd, raise);
            result = apply_to_state(s, cmd, new_item, at);
            if result.is_ok() {
                if let Some(r) = raise {
                    restack(&before, s, r);
                }
                resolve_slides(s);
                track_worship(s, now_ms());
                run_autos(&before, s);
                s.revision += 1;
                service_changed = s.service != before.service;
                scenes_changed = s.scene_set != before.scene_set;
                version_changed = s.bible_version != before.bible_version;
            } else {
                // Comando recusado não deixa nada pela metade.
                *s = before;
            }
        });
        if service_changed {
            self.persist_service();
        }
        if scenes_changed {
            self.persist_scenes();
        }
        if result.is_ok() {
            // Pôs outra coisa no ar: a câmera de antes da queda não volta mais sozinha.
            if raise.is_some() {
                *self.camera_back.lock().unwrap_or_else(|e| e.into_inner()) = None;
            }
            self.save_on_air();
        }
        if version_changed {
            let v = self.tx.borrow().bible_version.clone();
            if let Err(e) = self.db().set_setting(BIBLE_VERSION_KEY, &v) {
                tracing::warn!("não consegui salvar a versão da Bíblia: {e}");
            }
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
        // Câmera que estava no telão antes da queda: volta ao ar quando reconecta.
        let back = {
            let mut b = self.camera_back.lock().unwrap_or_else(|e| e.into_inner());
            if b.as_ref().is_some_and(|id| cameras.iter().any(|c| &c.id == id)) { b.take() } else { None }
        };
        self.tx.send_modify(|s| {
            if s.live_camera.as_ref().is_some_and(|id| !cameras.iter().any(|c| &c.id == id)) {
                s.live_camera = None;
            }
            if let Some(id) = back {
                s.live_camera = Some(id);
            }
            // A primeira entrada ligada entra nas câmeras que ainda não têm: as cenas prontas
            // funcionam sem configurar nada.
            if let Some(first) = cameras.first() {
                s.scene_set.first_input(&first.id);
            }
            s.cameras = cameras;
            s.revision += 1;
        });
        self.save_on_air();
    }

    /// A última versão da Bíblia escolhida, se ainda está instalada; senão a primeira instalada.
    fn default_bible_version(&self) -> String {
        let last = self.tx.borrow().bible_version.clone();
        let list = self.db().bible_versions().unwrap_or_default();
        list.iter().find(|v| v.abbrev.eq_ignore_ascii_case(&last)).or(list.first()).map(|v| v.abbrev.clone()).unwrap_or(last)
    }

    fn persist_scenes(&self) {
        match serde_json::to_string(&self.tx.borrow().scene_set) {
            Ok(json) => {
                if let Err(e) = self.db().set_setting(SCENES_KEY, &json) {
                    tracing::warn!("não consegui salvar as cenas: {e}");
                }
            }
            Err(e) => tracing::warn!("{e}"),
        }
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

    fn style(&self) -> crate::style::TextStyle {
        crate::GeneralSettings::load(&self.db()).unwrap_or_default().text
    }

    fn song_item(&self, id: i64) -> Result<ServiceItem> {
        let s = self.db().get_song(id)?;
        let g = crate::GeneralSettings::load(&self.db()).unwrap_or_default();
        let mut slides = song::to_slides(&s.lyrics, g.text.lines());
        // Nome e autor no primeiro e no último slide (o telão mostra se a
        // opção estiver ligada).
        let info = [s.title.trim(), s.artist.trim()].iter().filter(|x| !x.is_empty()).cloned().collect::<Vec<_>>().join(" · ");
        if !info.is_empty() && !slides.is_empty() {
            let last = slides.len() - 1;
            for i in [0, last] {
                slides[i].footer = Some(info.to_uppercase());
                slides[i].footer_kind = FooterKind::SongInfo;
            }
        }
        if g.song_blank_end && !slides.is_empty() {
            slides.push(Slide::new("Fim", ""));
        }
        let subtitle = [s.artist.as_str(), &format!("{} slides", slides.len())]
            .iter()
            .filter(|x| !x.is_empty())
            .cloned()
            .collect::<Vec<_>>()
            .join(" · ");
        // Sem tom na biblioteca, vale o do primeiro acorde da cifra.
        let key = match s.key.trim() {
            "" => crate::chords::guess_key(&song::all_rows(&slides)).unwrap_or_default(),
            k => k.to_string(),
        };
        Ok(ServiceItem {
            id: Uuid::new_v4(),
            adhoc: false,
            kind: ItemKind::Song,
            title: s.title,
            subtitle,
            source: Some(id.to_string()),
            slides,
            media: None,
            song: Some(SongMeta { key, play_key: String::new(), bpm: s.bpm, ccli: s.ccli.trim().to_string() }),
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
            adhoc: false,
            kind,
            title: m.name.clone(),
            subtitle,
            source: Some(m.id.to_string()),
            slides: vec![Slide::new(label, "")],
            media: Some(MediaRef {
                id: m.id,
                kind: m.kind,
                file: m.file,
                thumb: m.thumb,
                looped: m.looped,
                duration_ms: m.duration_ms,
                name: m.name,
                volume: m.volume,
            }),
            song: None,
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
        let max = self.style().verse_chars();
        let slides = verses
            .iter()
            .flat_map(|v| {
                // As partes de um versículo têm o mesmo rótulo: quem procura "3:16" acha a primeira.
                let label = format!("{}:{}", v.chapter, v.verse);
                let parts = crate::bible::split_verse(&v.text, max);
                let n = parts.len();
                parts
                    .into_iter()
                    .enumerate()
                    .map(|(i, text)| {
                        let part = if n > 1 { format!(" ({}/{n})", i + 1) } else { String::new() };
                        Slide {
                            footer: Some(format!("{book} {label}{part} · {version}")),
                            footer_kind: FooterKind::Reference,
                            ..Slide::new(label.clone(), text)
                        }
                    })
                    .collect::<Vec<_>>()
            })
            .collect::<Vec<_>>();
        let shown = Reference { verse_start: Some(verses[0].verse), verse_end: Some(verses.last().unwrap().verse), ..r };
        Ok(ServiceItem {
            id: Uuid::new_v4(),
            adhoc: false,
            kind: ItemKind::Bible,
            title: shown.display(),
            subtitle: format!("{version} · {} versículos", verses.len()),
            source: Some(format!("{}|{version}", shown.display())),
            slides,
            media: None,
            song: None,
        })
    }

    /// Monta de novo os versículos do culto (mudou o máximo de linhas). O que está no ar continua
    /// no mesmo versículo.
    fn refresh_bible(&self) {
        let fresh: Vec<(Uuid, Vec<Slide>)> = self
            .snapshot()
            .service
            .items
            .iter()
            .filter(|i| i.kind == ItemKind::Bible)
            .filter_map(|i| {
                let (refs, version) = i.source.as_deref()?.rsplit_once('|')?;
                Some((i.id, self.bible_item(refs, version).ok()?.slides))
            })
            .collect();
        self.tx.send_modify(|s| {
            for (id, slides) in fresh {
                let Some(it) = s.service.items.iter_mut().find(|i| i.id == id) else { continue };
                for c in [&mut s.live, &mut s.preview].into_iter().flatten().filter(|c| c.item == id) {
                    let label = it.slides.get(c.slide).map(|sl| sl.label.as_str());
                    c.slide = slides.iter().position(|sl| Some(sl.label.as_str()) == label).unwrap_or(0);
                }
                it.slides = slides;
            }
            resolve_slides(s);
            s.revision += 1;
        });
        self.persist_service();
    }

    /// Capítulo inteiro como item do culto, um versículo por slide. `None` se a versão não tem.
    fn bible_chapter(&self, version: &str, book: u8, chapter: u16) -> Result<Option<ServiceItem>> {
        let r = Reference { book, chapter, verse_start: None, verse_end: None };
        if self.db().verses(version, &r)?.is_empty() {
            return Ok(None);
        }
        let mut item = self.bible_item(&r.display(), version)?;
        // Título e origem do capítulo ("João 3"), não do intervalo de versículos.
        item.title = r.display();
        item.source = Some(format!("{}|{}", r.display(), version.to_uppercase()));
        Ok(Some(item))
    }

    /// Onde a leitura continua depois (ou antes) de um item da Bíblia: o capítulo do versículo
    /// vizinho e o slide dele. Passa de capítulo e de livro; `None` no fim (ou começo) da Bíblia.
    fn bible_continue(&self, item: &ServiceItem, forward: bool) -> Result<Option<(ServiceItem, usize)>> {
        let bad = || Error::Invalid("item da Bíblia sem referência".into());
        let (refs, version) = item.source.as_deref().and_then(|s| s.rsplit_once('|')).ok_or_else(bad)?;
        let book = reference::parse(refs)?.book;
        let edge = if forward { item.slides.last() } else { item.slides.first() };
        let (chapter, verse) = edge
            .and_then(|sl| sl.label.split_once(':'))
            .and_then(|(c, v)| Some((c.parse::<u16>().ok()?, v.parse::<u16>().ok()?)))
            .ok_or_else(bad)?;
        // Mesmo capítulo.
        if let Some(chap) = self.bible_chapter(version, book, chapter)? {
            // Versículo em partes: segue depois da última ou volta antes da primeira.
            let label = format!("{chapter}:{verse}");
            let same = |sl: &Slide| sl.label == label;
            if let Some(p) = if forward { chap.slides.iter().rposition(same) } else { chap.slides.iter().position(same) } {
                if forward && p + 1 < chap.slides.len() {
                    return Ok(Some((chap, p + 1)));
                }
                if !forward && p > 0 {
                    return Ok(Some((chap, p - 1)));
                }
            }
        }
        // Capítulo (ou livro) vizinho.
        let (b, c) = if forward {
            if chapter < self.db().chapter_count(version, book)? {
                (book, chapter + 1)
            } else if book < 66 {
                (book + 1, 1)
            } else {
                return Ok(None);
            }
        } else if chapter > 1 {
            (book, chapter - 1)
        } else if book > 1 {
            (book - 1, self.db().chapter_count(version, book - 1)?)
        } else {
            return Ok(None);
        };
        Ok(self.bible_chapter(version, b, c)?.map(|chap| {
            let slide = if forward { 0 } else { chap.slides.len() - 1 };
            (chap, slide)
        }))
    }
}

/// Música recém-lida do banco (cifra no tom original) levada a outro tom.
/// Sempre parte do original: subir e descer não desalinha os acordes.
fn in_key(fresh: &ServiceItem, play_key: &str) -> (Vec<Slide>, Option<SongMeta>) {
    let mut meta = fresh.song.clone().unwrap_or_default();
    let semis = crate::chords::semitones(&meta.key, play_key);
    let same = play_key.is_empty() || (semis == 0 && crate::chords::key_root(&meta.key).is_some());
    meta.play_key = if same { String::new() } else { play_key.to_string() };
    if meta.play_key.is_empty() {
        return (fresh.slides.clone(), Some(meta));
    }
    let flats = crate::chords::uses_flats(play_key);
    let slides = fresh
        .slides
        .iter()
        .map(|sl| Slide { chords: crate::chords::transpose_rows(&sl.chords, semis, flats), ..sl.clone() })
        .collect();
    (slides, Some(meta))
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
        // Foto/vídeo: entra por cima (pilha dinâmica, `restack`). O texto que estava no ar fica
        // embaixo, esperando: volta quando o vídeo acaba ou a foto sai. Próximo segue o texto.
        (Some(m), ItemKind::Image | ItemKind::Video) => {
            // Vídeo com som e música não tocam juntos: o mais novo vale.
            if m.kind == MediaKind::Video {
                stop_audio(s);
            }
            s.playback =
                Playback { playing: m.kind == MediaKind::Video, position_ms: 0, at_ms: now_ms(), muted: false, volume: m.volume.unwrap_or(s.playback.volume) };
            s.live_media = Some(m);
            s.live_media_item = Some(id);
            s.live_camera = None;
            if s.live.is_none() {
                s.preview = next_item;
            }
        }
        // Música: só som, o telão não muda.
        (Some(m), ItemKind::Audio) => {
            silence_video(s);
            let volume = m.volume.unwrap_or(s.audio_playback.volume);
            s.live_audio = Some(m);
            s.live_audio_item = Some(id);
            s.audio_playback = Playback { playing: true, position_ms: 0, at_ms: now_ms(), volume, ..s.audio_playback };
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

/// O que o comando põe no ar (pilha dinâmica). `Air`: texto ou mídia, conforme o item.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Raise {
    Air,
    Media,
    Interactive,
}

fn raise_of(cmd: &Command) -> Option<Raise> {
    use Command as C;
    Some(match cmd {
        C::GoLive { .. } | C::PreviewToLive | C::Next | C::Prev => Raise::Air,
        C::ShowBible { preview: false, .. } | C::ShowPresentation { preview: false, .. } => Raise::Air,
        C::SetMediaLayer { .. } | C::ShowRemote { .. } | C::ShowCamera { .. } | C::MediaPlay { audio: false } => Raise::Media,
        C::CountdownStart { .. }
        | C::QuizLoad { .. }
        | C::QuizGoto { .. }
        | C::QuizNext
        | C::QuizReveal
        | C::QuizRanking { .. }
        | C::RafflePick { .. }
        | C::InteractiveShow { .. } => Raise::Interactive,
        // Votos do quiz chegam o tempo todo: não puxam o quiz para cima.
        _ => return None,
    })
}

/// Foto/vídeo do culto indo ao ar (GoLive, prévia → ar) sobe a mídia, não o texto: o texto
/// que estava no ar fica embaixo, esperando o vídeo acabar ou a foto sair.
fn visual_air(s: &LiveState, cmd: &Command, r: Option<Raise>) -> Option<Raise> {
    let target = match cmd {
        Command::GoLive { item, .. } => Some(*item),
        Command::PreviewToLive => s.preview.map(|c| c.item),
        _ => None,
    };
    let kind = target.and_then(|id| s.service.items.iter().find(|i| i.id == id)).map(|i| i.kind);
    match (r, kind) {
        (Some(Raise::Air), Some(ItemKind::Image | ItemKind::Video)) => Some(Raise::Media),
        _ => r,
    }
}

/// Pilha dinâmica: o que acabou de entrar no ar cobre o que já estava (o
/// sorteio na tela e um vídeo em seguida: o vídeo fica por cima). Fundo em
/// loop vai para baixo de tudo, atrás do texto.
fn restack(before: &LiveState, s: &mut LiveState, r: Raise) {
    let media = |s: &mut LiveState| {
        let background = s.live_camera.is_none() && s.live_media.as_ref().is_some_and(|m| m.looped);
        if background {
            s.lower(Layer::Media);
        } else {
            s.raise(Layer::Media);
        }
    };
    let has_visual = |s: &LiveState| s.live_camera.is_some() || s.live_media.as_ref().is_some_and(|m| m.kind != MediaKind::Audio);
    match r {
        Raise::Air => {
            // Música (só som) não mexe no telão.
            let only_audio = s.live == before.live && s.live_media == before.live_media && s.live_audio != before.live_audio;
            if only_audio {
                return;
            }
            if s.live.is_some() {
                s.raise(Layer::Text);
            } else if has_visual(s) {
                media(s);
            }
        }
        Raise::Media if has_visual(s) => media(s),
        Raise::Interactive if s.interactive.showing.is_some() => s.raise(Layer::Interactive),
        _ => {}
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

/// O vídeo e a música no ar que já tocaram até o fim (sem repetir). Pausado não conta.
fn ended(s: &LiveState, now: u64) -> (bool, bool) {
    let over = |m: &Option<MediaRef>, kind: MediaKind, pb: &Playback| {
        m.as_ref().is_some_and(|m| m.kind == kind && !m.looped && m.duration_ms > 0) && pb.playing
            && pb.position_at(now) >= m.as_ref().map_or(0, |m| m.duration_ms)
    };
    (over(&s.live_media, MediaKind::Video, &s.playback), over(&s.live_audio, MediaKind::Audio, &s.audio_playback))
}

fn video_kind() -> MediaKind {
    MediaKind::Video
}

fn from_phone(file: &str) -> bool {
    crate::remote::is_remote(file) || file.starts_with(crate::remote::TEMP_PREFIX)
}

/// Põe uma foto ou vídeo no telão, ou uma música para tocar.
fn put_media(s: &mut LiveState, m: MediaRef, sound: bool) {
    if m.kind == MediaKind::Audio {
        silence_video(s);
        let volume = m.volume.unwrap_or(s.audio_playback.volume);
        s.live_audio = Some(m);
        s.live_audio_item = None;
        s.audio_playback = Playback { playing: true, position_ms: 0, at_ms: now_ms(), volume, ..s.audio_playback };
        return;
    }
    // Fundo direto da biblioteca entra sem som (dá para ligar nos controles).
    let volume = m.volume.unwrap_or(s.playback.volume);
    s.playback = Playback { playing: m.kind == MediaKind::Video, position_ms: 0, at_ms: now_ms(), muted: !sound, volume };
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

fn stop_audio(s: &mut LiveState) {
    s.live_audio = None;
    s.live_audio_item = None;
}

/// Um começou a tocar com som: o outro pausa.
fn yes() -> bool {
    true
}

fn check_scene(s: &LiveState, id: &str) -> Result<()> {
    s.scene_set.get(id).map(|_| ()).ok_or_else(|| Error::NotFound(format!("cena {id}")))
}

/// Prévia/ar de uma saída (criado na primeira vez: ar = primeira cena).
fn bus<'a>(s: &'a mut LiveState, output: &str) -> &'a mut crate::scenes::Bus {
    if let Some(i) = s.buses.iter().position(|b| b.output == output) {
        return &mut s.buses[i];
    }
    let first = s.scene_set.first_id();
    let second = s.scene_set.scenes.get(1).map(|x| x.id.clone()).unwrap_or_else(|| first.clone());
    s.buses.push(crate::scenes::Bus { output: output.to_string(), program: first, preview: second, transition_ms: 500, last_ms: 0, held: None });
    s.buses.last_mut().unwrap()
}

/// O conteúdo no ar que decide a cena de `output`: o de cima que tem regra. O que não tem regra não
/// conta: um vídeo sem regra sobre o versículo deixa a cena da Bíblia.
fn content(s: &LiveState, output: &str) -> Option<(crate::scenes::Trigger, Option<Uuid>)> {
    use crate::scenes::Trigger;
    let ruled = |t: Trigger, id: Option<Uuid>| s.scene_set.rule(t, output).map(|_| (t, id));
    let kind = |id: Uuid| s.service.items.iter().find(|i| i.id == id).map(|i| i.kind);
    if s.mode == OutputMode::Black {
        if let Some(c) = ruled(Trigger::Black, None) {
            return Some(c);
        }
    }
    s.layers().iter().rev().find_map(|l| {
        let (t, id) = match l {
            Layer::Interactive => (Trigger::Interactive, s.interactive.showing.map(|_| None::<Uuid>)?),
            Layer::Media => {
                let id = s.live_media_item.filter(|_| s.live_media.is_some())?;
                let t = match kind(id)? {
                    ItemKind::Video => Trigger::Video,
                    ItemKind::Image => Trigger::Image,
                    _ => return None,
                };
                (t, Some(id))
            }
            Layer::Text => {
                // "Limpar" esconde o texto: é como se tivesse saído.
                let id = s.live.filter(|_| s.mode != OutputMode::Clear)?.item;
                let t = match kind(id)? {
                    ItemKind::Bible => Trigger::Bible,
                    ItemKind::Song => Trigger::Song,
                    ItemKind::Presentation => Trigger::Presentation,
                    _ => return None,
                };
                (t, Some(id))
            }
        };
        ruled(t, id)
    })
}

/// Automações: a cena do conteúdo que entrou no ar ou, quando ele sai, a que a regra manda.
/// Trocou de cena à mão enquanto o conteúdo estava no ar? Ao sair, vale a escolha da pessoa.
fn run_autos(before: &LiveState, s: &mut LiveState) {
    use crate::scenes::{Held, Leave};
    // Mexer nas regras ou nas cenas não troca nada na hora.
    if !s.scene_set.on || s.scene_set != before.scene_set {
        return;
    }
    let mut outputs: Vec<String> = s.scene_set.rules.iter().map(|r| r.output.clone()).collect();
    outputs.sort();
    outputs.dedup();
    for out in outputs {
        let (was, now) = (content(before, &out), content(s, &out));
        if was == now {
            continue;
        }
        let rule = |c: Option<(crate::scenes::Trigger, Option<Uuid>)>| c.and_then(|(t, _)| s.scene_set.rule(t, &out).cloned());
        let (old, new) = (rule(was), rule(now));
        let b = bus(s, &out);
        let held = b.held.take();
        let by_hand = held.as_ref().is_some_and(|h| h.scene != b.program);
        let go = if let Some(enter) = new.and_then(|r| r.enter) {
            let base = match held {
                Some(h) if !by_hand => h.base,
                _ => b.program.clone(),
            };
            b.held = Some(Held { scene: enter.clone(), base });
            Some(enter)
        } else if by_hand {
            None
        } else {
            match old.map(|r| r.leave) {
                Some(Leave::Back) => held.map(|h| h.base),
                Some(Leave::Scene { id }) => Some(id),
                Some(Leave::Stay) | None => None,
            }
        };
        if let Some(id) = go.filter(|id| s.scene_set.get(id).is_some()) {
            to_air(bus(s, &out), id);
        }
    }
}

/// Põe a cena no ar; a que estava vai para a prévia.
fn to_air(b: &mut crate::scenes::Bus, scene: String) {
    if b.program != scene {
        b.preview = std::mem::replace(&mut b.program, scene);
        b.last_ms = b.transition_ms;
    }
}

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

fn apply_to_state(s: &mut LiveState, cmd: Command, new_item: Option<ServiceItem>, at: usize) -> Result<()> {
    match cmd {
        Command::AddSong { adhoc, .. } | Command::AddMedia { adhoc, .. } => {
            let fresh = new_item.expect("item montado antes");
            let same = |i: &ServiceItem| i.kind == fresh.kind && i.source == fresh.source;
            match s.service.items.iter_mut().find(|i| same(i) && (adhoc || i.adhoc)) {
                // Na hora: reaproveita o que já está no culto (não duplica). "Adicionar ao culto"
                // de um que entrou na hora: ele passa a ficar.
                Some(it) => it.adhoc &= adhoc,
                None => s.service.items.push(ServiceItem { adhoc, ..fresh }),
            }
        }
        Command::AddBible { .. } | Command::AddText { .. } | Command::AddPresentation { .. } => {
            s.service.items.push(new_item.expect("item montado antes"));
        }
        Command::ShowBible { preview, version, .. } => {
            show_now(s, new_item.expect("item montado antes"), at, preview);
            // Projetou nesta versão: ela vira a escolhida em todo lugar.
            s.bible_version = version.trim().to_uppercase();
        }
        Command::ShowPresentation { preview, .. } => {
            show_now(s, new_item.expect("item montado antes"), at, preview);
        }
        Command::SetBibleVersion { version } => {
            s.bible_version = version.trim().to_uppercase();
        }
        Command::RefreshBible => {}
        Command::RefreshSong { song_id } => {
            let fresh = new_item.expect("item montado antes");
            let src = song_id.to_string();
            for it in s.service.items.iter_mut().filter(|i| i.kind == ItemKind::Song && i.source.as_deref() == Some(&src)) {
                let play = it.song.as_ref().map(|m| m.play_key.clone()).unwrap_or_default();
                it.title = fresh.title.clone();
                it.subtitle = fresh.subtitle.clone();
                (it.slides, it.song) = in_key(&fresh, &play);
            }
        }
        Command::SetSongKey { item, key } => {
            let fresh = new_item.expect("item montado antes");
            let known = fresh.song.as_ref().is_some_and(|m| crate::chords::key_root(&m.key).is_some());
            if !key.trim().is_empty() && !known {
                return Err(Error::Invalid("Informe o tom da música (Editar letra) para mudar de tom.".into()));
            }
            let idx = find(s, item)?;
            let it = &mut s.service.items[idx];
            (it.slides, it.song) = in_key(&fresh, key.trim());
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
        Command::Next => continue_or_step(s, new_item, at, true)?,
        Command::Prev => continue_or_step(s, new_item, at, false)?,

        Command::SetMode { mode } => s.mode = mode,
        Command::ToggleMode { mode } => s.mode = if s.mode == mode { OutputMode::Normal } else { mode },
        Command::SetMediaLayer { sound, .. } => {
            let it = new_item.expect("item montado antes");
            put_media(s, it.media.expect("mídia"), sound);
        }
        Command::ShowRemote { kind, source, name, duration_ms } => {
            let known = match kind {
                MediaKind::Image => crate::remote::is_temp(&source),
                _ => crate::remote::url(&source).is_some(),
            };
            if !known {
                return Err(Error::NotFound("mídia do celular (projete de novo pelo app)".into()));
            }
            let m = MediaRef { id: 0, kind, file: source, thumb: None, looped: false, duration_ms, name, volume: None };
            put_media(s, m, true);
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
        Command::ScenePreview { output, scene } => {
            check_scene(s, &scene)?;
            bus(s, &output).preview = scene;
        }
        Command::SceneProgram { output, scene } => {
            check_scene(s, &scene)?;
            to_air(bus(s, &output), scene);
        }
        Command::SceneTake { output, cut } => {
            let b = bus(s, &output);
            std::mem::swap(&mut b.program, &mut b.preview);
            b.last_ms = if cut { 0 } else { b.transition_ms };
        }
        Command::SetSceneTransition { output, ms } => bus(s, &output).transition_ms = ms.min(5000),
        Command::SaveScene { scene } => s.scene_set.save(scene).map_err(Error::Invalid)?,
        Command::DeleteScene { id } => {
            if s.scene_set.scenes.len() <= 1 {
                return Err(Error::Invalid("precisa ficar pelo menos uma cena".into()));
            }
            s.scene_set.scenes.retain(|x| x.id != id);
            s.scene_set.prune_rules();
            let first = s.scene_set.first_id();
            for b in &mut s.buses {
                for slot in [&mut b.program, &mut b.preview] {
                    if *slot == id {
                        *slot = first.clone();
                    }
                }
            }
        }
        Command::MoveScene { id, to } => {
            let list = &mut s.scene_set.scenes;
            let from = list.iter().position(|x| x.id == id).ok_or_else(|| Error::NotFound(format!("cena {id}")))?;
            let sc = list.remove(from);
            list.insert(to.min(list.len()), sc);
        }
        Command::RestoreScene { id } => {
            if !s.scene_set.restore(&id) {
                return Err(Error::Invalid("esta cena não veio de um modelo".into()));
            }
        }
        Command::SetSceneRule { rule } => s.scene_set.set_rule(rule).map_err(Error::Invalid)?,
        Command::UseScenes { on } => s.scene_set.on = on,
        Command::SetSpeaker { name } => s.scene_set.speaker = name.trim().chars().take(60).collect(),
        Command::CountdownStart { .. }
        | Command::CountdownAdd { .. }
        | Command::CountdownPause { .. }
        | Command::QuizLoad { .. }
        | Command::QuizGoto { .. }
        | Command::QuizNext
        | Command::QuizReveal
        | Command::QuizRanking { .. }
        | Command::QuizVote { .. }
        | Command::QuizAuto { .. }
        | Command::QuizPresence { .. }
        | Command::QuizTick
        | Command::RafflePick { .. }
        | Command::InteractiveShow { .. } => {
            use crate::interactive::InteractiveCommand as I;
            let c = match cmd {
                Command::CountdownStart { seconds, title, subtitle } => I::CountdownStart { seconds, title, subtitle },
                Command::CountdownAdd { seconds } => I::CountdownAdd { seconds },
                Command::CountdownPause { paused } => I::CountdownPause { paused },
                Command::QuizLoad { quiz } => I::QuizLoad { quiz },
                Command::QuizGoto { index } => I::QuizGoto { index },
                Command::QuizNext => I::QuizNext,
                Command::QuizReveal => I::QuizReveal,
                Command::QuizRanking { on } => I::QuizRanking { on },
                Command::QuizVote { voter, name, option } => I::QuizVote { voter, name, option },
                Command::QuizAuto { on } => I::QuizAuto { on },
                Command::QuizPresence { online } => I::QuizPresence { online },
                Command::QuizTick => I::QuizTick,
                Command::RafflePick { pool, remove } => I::RafflePick { pool, remove },
                Command::InteractiveShow { what } => I::InteractiveShow { what },
                _ => unreachable!(),
            };
            s.interactive.apply(c, now_ms()).map_err(Error::Invalid)?;
        }
        Command::StopAudio => stop_audio(s),
        Command::MediaEnded { hold } => {
            // Confere de novo: entre a olhada do relógio e agora o operador pode ter posto outra coisa.
            let (video, audio) = ended(s, now_ms());
            if video && !hold {
                s.live_media = None;
                s.live_media_item = None;
            }
            if audio {
                stop_audio(s);
            }
        }
        Command::ClearLive => {
            s.live = None;
            s.live_media = None;
            s.live_media_item = None;
            s.live_camera = None;
            // "Tirar tudo" é tudo: sorteio, contagem e quiz também saem.
            s.interactive.showing = None;
            if s.mode != OutputMode::Black {
                s.mode = OutputMode::Normal;
            }
        }
        Command::SetTransition { transition, ms } => {
            s.transition = transition;
            s.transition_ms = ms.min(5000);
        }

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

        Command::SetItemVolume { item, volume } => {
            let idx = find(s, item)?;
            if let Some(m) = s.service.items[idx].media.as_mut() {
                m.volume = volume.map(|v| v.min(100));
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
        Command::RequestApproval { device, label, command } => {
            if matches!(*command, Command::RequestApproval { .. } | Command::ApprovePending { .. } | Command::RejectPending { .. }) {
                return Err(Error::Invalid("pedido inválido".into()));
            }
            // O mesmo aparelho pedindo de novo troca o pedido anterior.
            s.pending.retain(|p| p.device != device);
            s.pending.push(Pending { id: Uuid::new_v4(), device, label, command, at_ms: now_ms() });
            // Fila curta: os mais antigos caem.
            let extra = s.pending.len().saturating_sub(8);
            s.pending.drain(..extra);
        }
        // Tratado em `Engine::apply` (precisa reaplicar o pedido).
        Command::ApprovePending { .. } => {}
        Command::RejectPending { id } => s.pending.retain(|p| p.id != id),
    }
    Ok(())
}

/// Projeta na hora (Bíblia, apresentação da mídia). O mesmo conteúdo já no culto (mesma
/// `source`) é reaproveitado: clicar em outros versículos ou slides não enche a lista.
fn show_now(s: &mut LiveState, fresh: ServiceItem, at: usize, preview: bool) {
    let idx = match s.service.items.iter().position(|i| i.kind == fresh.kind && i.source == fresh.source) {
        Some(i) => {
            let (id, adhoc) = (s.service.items[i].id, s.service.items[i].adhoc);
            s.service.items[i] = ServiceItem { id, adhoc, ..fresh };
            i
        }
        // Entrou na hora (Bíblia, apresentação): sai do culto num dia novo (`Engine::new_day`).
        None => {
            s.service.items.push(ServiceItem { adhoc: true, ..fresh });
            s.service.items.len() - 1
        }
    };
    if preview {
        s.preview = Some(Cursor { item: s.service.items[idx].id, slide: at });
    } else {
        go_live(s, idx, at);
    }
}

/// Próximo/Anterior. Com `fresh`, a Bíblia chegou na ponta do item: ele vira o capítulo do
/// versículo vizinho (mesmo id) e esse versículo vai ao ar.
fn continue_or_step(s: &mut LiveState, fresh: Option<ServiceItem>, at: usize, forward: bool) -> Result<()> {
    match fresh {
        Some(fresh) if s.live.is_some_and(|c| c.item == fresh.id) => {
            let idx = find(s, fresh.id)?;
            s.service.items[idx] = fresh;
            go_live(s, idx, at);
            Ok(())
        }
        _ => step(s, forward),
    }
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

/// Corta um texto longo para o registro, sem partir um caractere.
pub fn clip(text: &str, max: usize) -> String {
    match text.char_indices().nth(max) {
        Some((i, _)) => format!("{}… (+{} caracteres)", &text[..i], text[i..].chars().count()),
        None => text.to_string(),
    }
}

/// O comando como JSON, curto o bastante para o registro.
pub fn describe_command(cmd: &Command) -> String {
    clip(&serde_json::to_string(cmd).unwrap_or_else(|_| format!("{cmd:?}")), 600)
}

/// Uma linha com o que importa do estado: modo, no ar, prévia, mídia.
pub fn summarize(s: &LiveState) -> String {
    let item = |c: &Option<Cursor>| {
        let c = c.as_ref()?;
        let it = s.service.items.iter().find(|i| i.id == c.item)?;
        Some(format!("{:?} “{}” slide {}/{}", it.kind, clip(&it.title, 60), c.slide + 1, it.slides.len()))
    };
    let mut out = format!("modo {:?}", s.mode);
    if let Some(l) = item(&s.live) {
        out += &format!(" · no ar: {l}");
    }
    if let Some(p) = item(&s.preview) {
        out += &format!(" · prévia: {p}");
    }
    if let Some(m) = &s.live_media {
        out += &format!(" · mídia: {}", m.file);
    }
    if let Some(a) = &s.live_audio {
        out += &format!(" · áudio: {}", a.file);
    }
    if let Some(c) = &s.live_camera {
        out += &format!(" · câmera: {c}");
    }
    if !s.pending.is_empty() {
        out += &format!(" · {} pedido(s) esperando", s.pending.len());
    }
    // Pilha fora da ordem de sempre: diz o que está por cima.
    if s.layers() != Layer::ALL {
        let names: Vec<&str> = s
            .layers()
            .iter()
            .map(|l| match l {
                Layer::Media => "mídia",
                Layer::Text => "texto",
                Layer::Interactive => "interativo",
            })
            .collect();
        out += &format!(" · pilha: {}", names.join(" < "));
    }
    out + &format!(" · {} itens no culto · rev {}", s.service.items.len(), s.revision)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn photo_and_music_from_the_phone_stay_out_of_the_library() {
        let e = Engine::new(Db::open_in_memory().unwrap());
        let show = |kind, source: &str| Command::ShowRemote { kind, source: source.into(), name: "Do celular".into(), duration_ms: 0 };
        assert!(e.apply(show(MediaKind::Image, "celular-outra.jpg")).is_err(), "só a cópia que chegou agora");
        crate::remote::keep_temp("celular-a.jpg");
        let song = crate::remote::register("192.168.0.7".parse().unwrap(), ":40123/v/som").unwrap();
        e.apply(show(MediaKind::Image, "celular-a.jpg")).unwrap();
        e.apply(show(MediaKind::Audio, &song)).unwrap();
        let s = e.snapshot();
        assert_eq!(s.live_media.unwrap().file, "celular-a.jpg", "a música toca sem tirar a foto");
        assert_eq!(s.live_audio.unwrap().file, song);
        assert!(s.audio_playback.playing);
        // Wi-Fi caiu: o relógio da música também espera.
        let at = s.audio_playback.at_ms;
        crate::remote::waiting(5_000, at);
        e.tick(now_ms());
        assert_eq!(e.snapshot().audio_playback.position_ms, 5_000);
    }

    #[test]
    fn phone_video_waits_for_the_network() {
        let e = Engine::new(Db::open_in_memory().unwrap());
        let show = |source: &str| {
            Command::ShowRemote { kind: MediaKind::Video, source: source.into(), name: "Testemunho".into(), duration_ms: 60_000 }
        };
        assert!(e.apply(show("http://10.0.0.1/x")).is_err(), "só o que o servidor registrou");
        let file = crate::remote::register("192.168.0.7".parse().unwrap(), ":40123/v/abc").unwrap();
        e.apply(show(&file)).unwrap();
        let p = e.snapshot().playback;
        assert!(p.playing && !p.muted && e.snapshot().service.items.is_empty());
        assert!(OnAir::of(&e.snapshot()).live_media.is_none());

        // Parou em 5 s: 50 s depois continua em 5 s, e não acabou.
        crate::remote::waiting(5_000, p.at_ms);
        let now = now_ms();
        e.tick(now);
        assert_eq!(e.snapshot().playback.position_at(now), 5_000);
        // Um pulo depois do recado não se perde.
        e.apply(Command::MediaSeek { ms: 30_000, audio: false }).unwrap();
        let sought = e.snapshot().playback;
        crate::remote::waiting(5_000, sought.at_ms.wrapping_sub(1));
        e.tick(now_ms());
        assert_eq!(e.snapshot().playback, sought);
    }

    #[test]
    fn debug_log_helpers_are_short_and_safe() {
        // Corta sem partir acento e diz quanto sobrou.
        assert_eq!(clip("ação", 2), "aç… (+2 caracteres)");
        assert_eq!(clip("curto", 10), "curto");
        let e = engine_with_bible();
        e.apply(Command::ShowBible { reference: "gn 1 2".into(), version: "tst".into(), preview: false }).unwrap();
        let line = summarize(&e.snapshot());
        assert!(line.contains("no ar: Bible “Gênesis 1” slide 2/3"), "{line}");
        assert!(describe_command(&Command::ClearLive).contains("clear_live"));
    }

    fn engine_with_song() -> (Arc<Engine>, Uuid) {
        let db = Db::open_in_memory().unwrap();
        let id = db
            .save_song(&Song { title: "Exemplo".into(), lyrics: "[V1]\na\n\nb\n\nc".into(), ..Default::default() })
            .unwrap();
        let e = Engine::new(db);
        e.apply(Command::AddSong { song_id: id, adhoc: false }).unwrap();
        let item = e.snapshot().service.items[0].id;
        (e, item)
    }

    /// Bíblia de teste: Gênesis 1 (3 versículos), Gênesis 2 (2) e Êxodo 1 (2).
    fn engine_with_bible() -> Arc<Engine> {
        let mut db = Db::open_in_memory().unwrap();
        let v = |b: u8, c: u16, n: u16| (1..=n).map(move |i| (b, c, i, format!("{b}.{c}.{i}")));
        let verses: Vec<_> = v(1, 1, 3).chain(v(1, 2, 2)).chain(v(2, 1, 2)).collect();
        db.import_verses("TST", "Teste", "", false, &verses).unwrap();
        Engine::new(db)
    }

    #[test]
    fn long_verses_go_in_parts_when_there_is_a_line_limit() {
        let mut db = Db::open_in_memory().unwrap();
        let long = "palavra comprida ".repeat(12);
        db.import_verses("TST", "Teste", "", false, &[(1, 1, 1, "curto".into()), (1, 1, 2, long), (1, 1, 3, "fim".into())]).unwrap();
        let e = Engine::new(db);
        let foot = |e: &Engine| e.snapshot().live_slide.and_then(|s| s.footer).unwrap_or_default();
        let limit = |e: &Engine, n: u8| {
            let mut g = crate::GeneralSettings::load(&e.db()).unwrap();
            g.text.bible_max_lines = n;
            g.save(&e.db()).unwrap();
            e.apply(Command::RefreshBible).unwrap();
        };
        e.apply(Command::ShowBible { reference: "gn 1 2".into(), version: "tst".into(), preview: false }).unwrap();
        assert_eq!(e.snapshot().service.items[0].slides.len(), 3, "sem limite, inteiro");
        limit(&e, 3);
        let s = e.snapshot();
        assert_eq!((s.service.items[0].slides.len(), foot(&e).as_str()), (5, "GÊNESIS 1:2 (1/3) · TST"));
        assert!(s.service.items[0].subtitle.contains("3 versículos"));
        // Próximo passa as partes e segue para o versículo seguinte; Anterior volta pela última.
        for want in ["(2/3)", "(3/3)", "1:3 ·"] {
            e.apply(Command::Next).unwrap();
            assert!(foot(&e).contains(want), "{} {want}", foot(&e));
        }
        e.apply(Command::Prev).unwrap();
        assert!(foot(&e).contains("(3/3)"));
        // Só o versículo dividido, no culto: na ponta, continua no vizinho certo.
        e.apply(Command::AddBible { reference: "gn 1 2".into(), version: "tst".into() }).unwrap();
        let planned = e.snapshot().service.items[1].id;
        e.apply(Command::GoLive { item: planned, slide: 2 }).unwrap();
        e.apply(Command::Next).unwrap();
        assert!(foot(&e).contains("1:3"));
        limit(&e, 0);
        assert!(foot(&e).contains("1:3"), "continua no mesmo versículo");
    }

    #[test]
    fn last_bible_version_is_used_everywhere() {
        let e = engine_with_bible();
        {
            let mut db = e.db();
            db.import_verses("OUT", "Outra", "", false, &[(1, 1, 1, "outra 1.1.1".into())]).unwrap();
        }
        let show = |v: &str| Command::ShowBible { reference: "gn 1 1".into(), version: v.into(), preview: false };
        let text = |e: &Engine| e.snapshot().live_slide.map(|s| s.text).unwrap_or_default();
        // Nunca escolheu: a primeira instalada.
        e.apply(show("")).unwrap();
        assert_eq!(text(&e), "outra 1.1.1");
        // Projetou na TST: o pedido sem versão (celular) vai na TST.
        e.apply(show("tst")).unwrap();
        assert_eq!(e.snapshot().bible_version, "TST");
        e.apply(Command::ClearLive).unwrap();
        e.apply(show("")).unwrap();
        assert_eq!(text(&e), "1.1.1");
        // Trocou a versão na lista sem projetar: vale também; e fica gravada para a próxima vez.
        e.apply(Command::SetBibleVersion { version: "out".into() }).unwrap();
        e.apply(show("")).unwrap();
        assert_eq!(text(&e), "outra 1.1.1");
        let db = std::mem::replace(&mut *e.db(), Db::open_in_memory().unwrap());
        assert_eq!(Engine::new(db).snapshot().bible_version, "OUT");
    }

    #[test]
    fn bible_next_always_goes_to_the_next_verse() {
        let e = engine_with_bible();
        let label = |e: &Engine| e.snapshot().live_slide.map(|s| s.label).unwrap_or_default();
        let title = |e: &Engine, i: usize| e.snapshot().service.items[i].title.clone();
        let show = |r: &str, preview: bool| Command::ShowBible { reference: r.into(), version: "tst".into(), preview };

        // Um versículo: o capítulo inteiro entra, o versículo vai ao ar e a prévia já é o seguinte.
        e.apply(show("gn 1 2", false)).unwrap();
        assert_eq!(e.snapshot().service.items.len(), 1);
        assert_eq!(title(&e, 0), "Gênesis 1");
        assert_eq!(label(&e), "1:2");
        assert_eq!(e.snapshot().preview_slide.map(|s| s.label).as_deref(), Some("1:3"));
        e.apply(Command::Next).unwrap();
        assert_eq!(label(&e), "1:3");

        // Fim do capítulo: segue no próximo, no mesmo item. Depois passa de livro.
        e.apply(Command::Next).unwrap();
        assert_eq!((label(&e), title(&e, 0)), ("2:1".into(), "Gênesis 2".into()));
        e.apply(Command::Next).unwrap();
        e.apply(Command::Next).unwrap();
        assert_eq!((label(&e), title(&e, 0)), ("1:1".into(), "Êxodo 1".into()));
        assert_eq!(e.snapshot().service.items.len(), 1);

        // Anterior volta de livro e de capítulo.
        e.apply(Command::Prev).unwrap();
        assert_eq!((label(&e), title(&e, 0)), ("2:2".into(), "Gênesis 2".into()));

        // Outro versículo do mesmo capítulo reaproveita o item (a lista não enche).
        e.apply(show("gn 2 1", false)).unwrap();
        assert_eq!(e.snapshot().service.items.len(), 1);
        assert_eq!(label(&e), "2:1");

        // Intervalo planejado (Adicionar ao culto) também continua depois do último versículo.
        e.apply(Command::AddBible { reference: "gn 1 1-2".into(), version: "tst".into() }).unwrap();
        let planned = e.snapshot().service.items[1].id;
        e.apply(Command::GoLive { item: planned, slide: 1 }).unwrap();
        e.apply(Command::Next).unwrap();
        assert_eq!(label(&e), "1:3");
        assert_eq!(e.snapshot().live.map(|c| c.item), Some(planned));

        // Só na prévia: o ar não muda.
        e.apply(show("ex 1 2", true)).unwrap();
        assert_eq!(label(&e), "1:3");
        assert_eq!(e.snapshot().preview_slide.map(|s| s.label).as_deref(), Some("1:2"));

        // Fim desta Bíblia: Próximo fica onde está.
        e.apply(show("ex 1 2", false)).unwrap();
        e.apply(Command::Next).unwrap();
        assert_eq!((label(&e), title(&e, 2)), ("1:2".into(), "Êxodo 1".into()));

        // Versículo que não existe.
        assert!(e.apply(show("gn 1 9", false)).is_err());
    }

    #[test]
    fn presentations_from_the_library_go_live_without_duplicates() {
        let db = Db::open_in_memory().unwrap();
        let slides: Vec<Slide> = (1..=3).map(|i| Slide::new(format!("Slide {i}"), format!("texto {i}"))).collect();
        let p = db.add_presentation("Pregação", &slides, 10, false).unwrap();
        let e = Engine::new(db);
        e.apply(Command::ShowPresentation { id: p.id, slide: 0, preview: false }).unwrap();
        let st = e.snapshot();
        assert_eq!(st.service.items.len(), 1);
        assert_eq!(st.service.items[0].kind, ItemKind::Presentation);
        assert_eq!(st.live_slide.map(|s| s.text).as_deref(), Some("texto 1"));
        e.apply(Command::Next).unwrap();
        assert_eq!(e.snapshot().live_slide.map(|s| s.text).as_deref(), Some("texto 2"));
        // De novo (outro slide, fora do intervalo): reaproveita o item.
        e.apply(Command::ShowPresentation { id: p.id, slide: 99, preview: false }).unwrap();
        assert_eq!(e.snapshot().service.items.len(), 1);
        assert_eq!(e.snapshot().live_slide.map(|s| s.text).as_deref(), Some("texto 3"));
        assert!(e.apply(Command::ShowPresentation { id: 999, slide: 0, preview: false }).is_err());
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
            e.apply(Command::AddSong { song_id: 1, adhoc: false }).unwrap();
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
    fn last_on_air_goes_on_top() {
        let (e, song_item) = engine_with_song();
        let (vid, bg) = {
            let db = e.db();
            (
                db.add_media(MediaKind::Video, "Avisos", "v.mp4", 1, false).unwrap().id,
                db.add_media(MediaKind::Video, "Ondas", "o.mp4", 1, true).unwrap().id,
            )
        };
        e.apply(Command::AddMedia { media_id: vid, adhoc: false }).unwrap();
        let v_item = e.snapshot().service.items.iter().find(|i| i.kind == ItemKind::Video).unwrap().id;
        assert_eq!(e.snapshot().layers(), Layer::ALL);
        let pick = || Command::RafflePick { pool: vec!["7".into(), "12".into()], remove: true };

        // O número do sorteio na tela e depois o vídeo: o vídeo fica por cima.
        e.apply(pick()).unwrap();
        assert!(e.snapshot().above(Layer::Interactive, Layer::Media));
        e.apply(Command::GoLive { item: v_item, slide: 0 }).unwrap();
        let s = e.snapshot();
        assert!(s.above(Layer::Media, Layer::Interactive) && s.interactive.showing.is_some());
        // Pausar e voltar a tocar não muda; sortear de novo traz o sorteio.
        e.apply(Command::MediaPause { audio: false }).unwrap();
        assert!(e.snapshot().above(Layer::Media, Layer::Interactive));
        e.apply(pick()).unwrap();
        assert!(e.snapshot().above(Layer::Interactive, Layer::Media));
        e.apply(Command::MediaPlay { audio: false }).unwrap();
        assert!(e.snapshot().above(Layer::Media, Layer::Interactive));

        // A letra entra por cima de tudo.
        e.apply(Command::GoLive { item: song_item, slide: 0 }).unwrap();
        assert_eq!(e.snapshot().layers()[2], Layer::Text);
        e.apply(Command::Next).unwrap();
        assert_eq!(e.snapshot().layers()[2], Layer::Text);

        // Fundo em loop vai para baixo de tudo, atrás do texto.
        e.apply(Command::SetMediaLayer { media_id: bg, sound: false }).unwrap();
        let s = e.snapshot();
        assert_eq!(s.layers()[0], Layer::Media);
        assert!(s.above(Layer::Text, Layer::Media));
        // Esconder o sorteio não reordena; prévia da Bíblia também não.
        e.apply(Command::InteractiveShow { what: None }).unwrap();
        assert_eq!(e.snapshot().layers(), s.layers());
    }

    #[test]
    fn verse_waits_under_a_video_and_comes_back() {
        let e = engine_with_bible();
        let (vid, pic) = {
            let db = e.db();
            (
                db.add_media(MediaKind::Video, "Avisos", "v.mp4", 1, false).unwrap().id,
                db.add_media(MediaKind::Image, "Foto", "f.jpg", 0, false).unwrap().id,
            )
        };
        e.apply(Command::ShowBible { reference: "gn 1 1".into(), version: "tst".into(), preview: false }).unwrap();
        let verse = e.snapshot().live;
        let preview = e.snapshot().preview;
        e.apply(Command::AddMedia { media_id: vid, adhoc: false }).unwrap();
        e.apply(Command::AddMedia { media_id: pic, adhoc: false }).unwrap();
        let item = |k: ItemKind| e.snapshot().service.items.iter().find(|i| i.kind == k).unwrap().id;
        let (v_item, p_item) = (item(ItemKind::Video), item(ItemKind::Image));

        // O vídeo entra por cima; o versículo fica embaixo, com a prévia do seguinte.
        e.apply(Command::GoLive { item: v_item, slide: 0 }).unwrap();
        let s = e.snapshot();
        assert_eq!(s.live, verse);
        assert_eq!(s.preview, preview);
        assert!(s.live_media.is_some() && s.above(Layer::Media, Layer::Text));
        // Vídeo do culto que sai (ou acaba): o versículo aparece de novo.
        e.apply(Command::ClearMedia).unwrap();
        assert_eq!(e.snapshot().live, verse);
        // Foto por cima; tocar o mesmo vídeo de novo também fica por cima.
        e.apply(Command::GoLive { item: p_item, slide: 0 }).unwrap();
        assert!(e.snapshot().above(Layer::Media, Layer::Text));
        e.apply(Command::GoLive { item: v_item, slide: 0 }).unwrap();
        e.apply(Command::GoLive { item: v_item, slide: 0 }).unwrap();
        assert!(e.snapshot().above(Layer::Media, Layer::Text));
        // Próximo segue a leitura: o versículo seguinte entra e o vídeo do culto sai.
        e.apply(Command::Next).unwrap();
        let s = e.snapshot();
        assert_eq!(s.live_slide.as_ref().map(|x| x.label.as_str()), Some("1:2"));
        assert!(s.live_media.is_none() && s.layers()[2] == Layer::Text);
    }

    #[test]
    fn old_state_without_stack_uses_the_old_order() {
        let mut v = serde_json::to_value(LiveState::default()).unwrap();
        v.as_object_mut().unwrap().remove("stack");
        let s: LiveState = serde_json::from_value(v).unwrap();
        assert_eq!(s.layers(), Layer::ALL);
        let broken = LiveState { stack: vec![Layer::Text, Layer::Text], ..Default::default() };
        assert_eq!(broken.layers(), Layer::ALL);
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
        e.apply(Command::AddMedia { media_id: id, adhoc: false }).unwrap();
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

        // Começo suave: sobe até o volume e depois não mexe mais (nem ao voltar da pausa).
        let start = crate::model::Playback { playing: true, position_ms: 0, at_ms: 0, volume: 80, muted: false };
        let at = |ms| start.level_at(ms, 1000);
        assert_eq!((at(0), at(500), at(1000), at(90_000)), (0, 40, 80, 80));
        assert_eq!(start.level_at(0, 0), 80, "desligado");

        // Volume próprio: vale ao entrar no ar; sem ele, fica o do controle.
        e.apply(Command::MediaVolume { volume: 70, audio: false }).unwrap();
        e.apply(Command::SetItemVolume { item: item.id, volume: Some(40) }).unwrap();
        assert_eq!(e.snapshot().playback.volume, 70, "o que está tocando não muda");
        e.apply(Command::GoLive { item: item.id, slide: 0 }).unwrap();
        assert_eq!(e.snapshot().playback.volume, 40);
        e.apply(Command::SetItemLoop { item: item.id, looped: true }).unwrap();
        assert!(e.snapshot().live_media.unwrap().looped);

        // Texto entra POR CIMA: o vídeo continua no nível 1.
        e.apply(Command::MediaPlay { audio: false }).unwrap();
        e.apply(Command::GoLive { item: song_item, slide: 0 }).unwrap();
        let s = e.snapshot();
        assert!(s.live_media.is_some() && s.playback.playing);
        assert_eq!(s.live_slide.unwrap().text, "a");

        // Vídeo em loop é fundo: entra de novo e continua atrás do texto, que fica no ar.
        e.apply(Command::GoLive { item: item.id, slide: 0 }).unwrap();
        assert!(e.snapshot().live.is_some() && e.snapshot().above(Layer::Text, Layer::Media));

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
        e.apply(Command::AddMedia { media_id: audio, adhoc: false }).unwrap();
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
    fn finished_countdown_leaves_the_screen_by_itself() {
        let (e, _) = engine_with_song();
        e.apply(Command::CountdownStart { seconds: 1, title: "O culto começa em".into(), subtitle: String::new() }).unwrap();
        let ends = e.snapshot().interactive.countdown.unwrap().ends_ms;
        assert!(!e.tick(ends + COUNTDOWN_OFF_MS - 1), "zerou há pouco: fica");
        assert_eq!(e.snapshot().interactive.showing, Some(crate::interactive::Showing::Countdown));
        assert!(e.tick(ends + COUNTDOWN_OFF_MS));
        assert_eq!(e.snapshot().interactive.showing, None);
        // Pausada nunca sai sozinha.
        e.apply(Command::CountdownStart { seconds: 1, title: String::new(), subtitle: String::new() }).unwrap();
        e.apply(Command::CountdownPause { paused: true }).unwrap();
        assert!(!e.tick(u64::MAX / 2));
        // Desligado em Configurações › Geral: fica até o operador tirar.
        e.apply(Command::CountdownPause { paused: false }).unwrap();
        let g = crate::GeneralSettings { countdown_auto_off: false, ..Default::default() };
        g.save(&e.db()).unwrap();
        assert!(!e.tick(u64::MAX / 2));
    }

    #[test]
    fn finished_video_and_song_leave_the_air_by_themselves() {
        let e = Engine::new(Db::open_in_memory().unwrap());
        let add = |kind, file: &str, looped| {
            let id = e.db().add_media(kind, file, file, 1000, false).unwrap().id;
            e.db().set_media_info(id, &crate::media::MediaInfo { width: 0, height: 0, duration_ms: 60_000 }).unwrap();
            if looped {
                e.db().set_media_flags(id, false, true).unwrap();
            }
            e.apply(Command::AddMedia { media_id: id, adhoc: true }).unwrap();
            e.snapshot().service.items.last().unwrap().id
        };
        let video = add(MediaKind::Video, "v.mp4", false);
        let song = add(MediaKind::Audio, "h.mp3", false);
        let on_loop = add(MediaKind::Video, "l.mp4", true);
        // `MediaEnded` usa o relógio de verdade: adianta a mídia em vez da hora.
        let seek_end = |song: bool| {
            e.tx.send_modify(|s| {
                let p = if song { &mut s.audio_playback } else { &mut s.playback };
                (p.position_ms, p.at_ms) = (60_000, now_ms());
            });
        };
        let on_air = || (e.snapshot().live_media.is_some(), e.snapshot().live_audio.is_some());

        e.apply(Command::GoLive { item: video, slide: 0 }).unwrap();
        e.tick(now_ms());
        assert_eq!(on_air(), (true, false), "ainda tocando: fica");
        seek_end(false);
        // Pausado no fim não sai; tocando, sai.
        e.tx.send_modify(|s| s.playback.playing = false);
        e.tick(now_ms());
        assert_eq!(on_air(), (true, false));
        e.tx.send_modify(|s| s.playback.playing = true);
        e.tick(now_ms());
        assert_eq!(on_air(), (false, false));
        assert_eq!(e.snapshot().live_media_item, None);

        // Em repetição: continua.
        e.apply(Command::GoLive { item: on_loop, slide: 0 }).unwrap();
        seek_end(false);
        e.tick(now_ms());
        assert_eq!(on_air(), (true, false));

        // "Ficar no último quadro": o vídeo fica, a música sai.
        let g = crate::GeneralSettings { video_end_hold: true, ..Default::default() };
        g.save(&e.db()).unwrap();
        e.apply(Command::GoLive { item: song, slide: 0 }).unwrap();
        seek_end(true);
        e.tick(now_ms());
        assert!(e.snapshot().live_audio.is_none() && e.snapshot().live_audio_item.is_none());
        e.apply(Command::GoLive { item: video, slide: 0 }).unwrap();
        seek_end(false);
        let rev = e.snapshot().revision;
        e.tick(now_ms());
        assert_eq!((on_air(), e.snapshot().revision), ((true, false), rev), "fica, e sem mexer no estado a cada volta");
    }

    #[test]
    fn after_a_crash_what_was_on_air_comes_back() {
        let e = engine_with_bible();
        let song = e.db().add_media(MediaKind::Audio, "Hino", "h.mp3", 200_000, false).unwrap().id;
        e.set_cameras(vec![Camera { id: "pc-cam".into(), name: "Webcam".into() }]);
        e.apply(Command::ShowBible { reference: "gn 1 2".into(), version: "tst".into(), preview: false }).unwrap();
        e.apply(Command::AddMedia { media_id: song, adhoc: false }).unwrap();
        let a_item = e.snapshot().service.items.iter().find(|i| i.kind == ItemKind::Audio).unwrap().id;
        e.apply(Command::GoLive { item: a_item, slide: 0 }).unwrap();
        e.apply(Command::SceneProgram { output: "main".into(), scene: "projecao-canto".into() }).unwrap();
        let before = e.snapshot();
        let crashed = before.audio_playback.at_ms + 30_000;

        // Caiu: o banco fica, o programa abre de novo vazio e o launcher pede para voltar.
        let db = std::mem::replace(&mut *e.db(), Db::open_in_memory().unwrap());
        let e2 = Engine::new(db);
        assert!(e2.snapshot().live.is_none());
        assert!(e2.recover(crashed));
        let s = e2.snapshot();
        assert_eq!(s.live, before.live);
        assert_eq!(s.live_slide.as_ref().map(|x| x.label.as_str()), Some("1:2"));
        assert_eq!(s.live_audio, before.live_audio);
        assert!(s.audio_playback.playing);
        assert_eq!(s.audio_playback.position_ms, before.audio_playback.position_at(crashed), "música do ponto em que caiu");
        assert_eq!(s.buses.iter().find(|b| b.output == "main").map(|b| b.program.as_str()), Some("projecao-canto"));
        assert_eq!(s.stack, before.stack);

        // Câmera no telão quando caiu: volta quando reconectar.
        let cam = || vec![Camera { id: "pc-cam".into(), name: "Webcam".into() }];
        e2.set_cameras(cam());
        e2.apply(Command::ShowCamera { id: "pc-cam".into() }).unwrap();
        let db = std::mem::replace(&mut *e2.db(), Db::open_in_memory().unwrap());
        let e2 = Engine::new(db);
        e2.recover(now_ms());
        assert!(e2.snapshot().live_camera.is_none());
        e2.set_cameras(cam());
        assert_eq!(e2.snapshot().live_camera.as_deref(), Some("pc-cam"));

        // Abrir normalmente começa limpo: uma queda logo depois não traz a reunião de antes.
        let db = std::mem::replace(&mut *e2.db(), Db::open_in_memory().unwrap());
        let e3 = Engine::new(db);
        e3.save_on_air();
        let db = std::mem::replace(&mut *e3.db(), Db::open_in_memory().unwrap());
        let e4 = Engine::new(db);
        e4.recover(now_ms());
        assert!(e4.snapshot().live.is_none() && e4.snapshot().live_audio.is_none());
    }

    #[test]
    fn items_projected_on_the_fly_leave_the_service_on_a_new_day() {
        let e = engine_with_bible();
        let (hino, video) = {
            let db = e.db();
            let hino = db.save_song(&Song { title: "Hino".into(), lyrics: "a\n\nb".into(), ..Default::default() }).unwrap();
            (hino, db.add_media(MediaKind::Video, "Avisos", "v.mp4", 1, false).unwrap().id)
        };
        assert_eq!(e.new_day("2026-12-24"), 0);
        // Montado antes: fica.
        e.apply(Command::AddSong { song_id: hino, adhoc: false }).unwrap();
        // Na hora: Bíblia, vídeo da Mídia (projetado duas vezes: um item só).
        e.apply(Command::ShowBible { reference: "gn 1 1".into(), version: "tst".into(), preview: false }).unwrap();
        e.apply(Command::AddMedia { media_id: video, adhoc: true }).unwrap();
        e.apply(Command::AddMedia { media_id: video, adhoc: true }).unwrap();
        let adhoc = |e: &Engine| e.snapshot().service.items.iter().map(|i| i.adhoc).collect::<Vec<_>>();
        assert_eq!(adhoc(&e), [false, true, true]);
        // "Adicionar ao culto" do vídeo que entrou na hora: passa a ficar, sem duplicar.
        e.apply(Command::AddMedia { media_id: video, adhoc: false }).unwrap();
        assert_eq!(adhoc(&e), [false, true, false]);
        // Mesmo dia (abriu de novo, ou voltou de uma queda): nada sai.
        assert_eq!(e.new_day("2026-12-24"), 0);
        // Dia novo: a Bíblia projetada na hora sai; o que foi montado fica.
        assert_eq!(e.new_day("2026-12-25"), 1);
        let s = e.snapshot();
        assert_eq!(s.service.items.iter().map(|i| i.kind).collect::<Vec<_>>(), [ItemKind::Song, ItemKind::Video]);
        assert!(s.live.is_none());
    }

    #[test]
    fn clear_live_takes_off_interactive_too() {
        let (e, song) = engine_with_song();
        e.apply(Command::GoLive { item: song, slide: 0 }).unwrap();
        e.apply(Command::RafflePick { pool: vec!["Maria".into()], remove: false }).unwrap();
        e.apply(Command::ClearLive).unwrap();
        let s = e.snapshot();
        assert!(s.live.is_none() && s.interactive.showing.is_none());
        // O sorteio continua guardado: dá para mostrar de novo.
        assert!(s.interactive.raffle.is_some());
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
        e.apply(Command::AddMedia { media_id: vid, adhoc: false }).unwrap();
        e.apply(Command::AddMedia { media_id: aud, adhoc: false }).unwrap();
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
    fn converted_media_changes_everywhere() {
        let db = Db::open_in_memory().unwrap();
        let v = db.add_media(crate::MediaKind::Video, "Fundo", "a.webm", 1, false).unwrap();
        let other = db.add_media(crate::MediaKind::Video, "Outro", "o.mp4", 1, false).unwrap();
        let e = Engine::new(db);
        for id in [v.id, other.id] {
            e.apply(Command::AddMedia { media_id: id, adhoc: false }).unwrap();
        }
        e.apply(Command::SetWallpaper { wallpaper: Background::Video { file: "a.webm".into(), thumb: None } }).unwrap();
        let before = e.snapshot().revision;
        e.media_file_changed(v.id, "a.webm", "b.mp4");
        let s = e.snapshot();
        let files: Vec<_> = s.service.items.iter().map(|i| i.media.as_ref().unwrap().file.clone()).collect();
        assert_eq!(files, ["b.mp4", "o.mp4"]);
        assert_eq!(s.wallpaper, Background::Video { file: "b.mp4".into(), thumb: None });
        assert!(s.revision > before);
        assert!(e.db().setting(WALLPAPER_KEY).unwrap().unwrap().contains("b.mp4"), "gravado");
        assert!(e.db().setting(SERVICE_KEY).unwrap().unwrap().contains("b.mp4"), "gravado");
        e.media_file_changed(v.id, "nada.mp4", "c.mp4");
        assert_eq!(e.snapshot().revision, s.revision, "nada usava: nada muda");
    }

    #[test]
    fn wallpaper_is_saved_and_clear_live_goes_back_to_it() {
        let db = Db::open_in_memory().unwrap();
        let id = db.save_song(&Song { title: "x".into(), lyrics: "a".into(), ..Default::default() }).unwrap();
        let e = Engine::new(db);
        let wp = Background::Image { file: "logo.png".into() };
        e.apply(Command::SetWallpaper { wallpaper: wp.clone() }).unwrap();
        assert_eq!(e.db().setting(WALLPAPER_KEY).unwrap().as_deref(), Some(r#"{"type":"image","file":"logo.png"}"#));

        e.apply(Command::AddSong { song_id: id, adhoc: false }).unwrap();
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
        let s = e.snapshot();
        assert!(s.stage.service_started_ms.is_some());
        assert_eq!((s.stage.stats.slides, s.stage.stats.songs), (3, 1));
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
    fn scene_rules_enter_leave_and_respect_the_person() {
        use crate::scenes::{Leave, Rule, Trigger};
        let (e, song) = engine_with_song();
        let vid = e.db().add_media(MediaKind::Video, "Avisos", "v.mp4", 1, false).unwrap().id;
        e.apply(Command::AddMedia { media_id: vid, adhoc: false }).unwrap();
        let video = e.snapshot().service.items.iter().find(|i| i.kind == ItemKind::Video).unwrap().id;
        let air = || e.snapshot().buses.iter().find(|b| b.output == "main").unwrap().program.clone();
        let rule = |on, enter: Option<&str>, leave| {
            let rule = Rule { on, output: "main".into(), enter: enter.map(Into::into), leave };
            e.apply(Command::SetSceneRule { rule }).unwrap();
        };
        e.apply(Command::UseScenes { on: true }).unwrap();
        rule(Trigger::Song, Some("pastor-projecao"), Leave::Back);
        rule(Trigger::Video, Some("projecao"), Leave::Scene { id: "pastor".into() });
        e.apply(Command::SceneProgram { output: "main".into(), scene: "logo".into() }).unwrap();

        // Entra a do conteúdo; ao sair, volta a de antes.
        e.apply(Command::GoLive { item: song, slide: 0 }).unwrap();
        assert_eq!(air(), "pastor-projecao");
        e.apply(Command::ClearText).unwrap();
        assert_eq!(air(), "logo");

        // Vídeo por cima da letra: vale a do vídeo; ao parar, volta a da letra, que ainda está no ar.
        e.apply(Command::GoLive { item: song, slide: 0 }).unwrap();
        e.apply(Command::GoLive { item: video, slide: 0 }).unwrap();
        assert_eq!(air(), "projecao");
        e.apply(Command::ClearMedia).unwrap();
        let back = if e.snapshot().live.is_some() { "pastor-projecao" } else { "pastor" };
        assert_eq!(air(), back);
        e.apply(Command::ClearText).unwrap();

        // Sozinho, o vídeo leva à cena escolhida.
        e.apply(Command::GoLive { item: video, slide: 0 }).unwrap();
        e.apply(Command::ClearMedia).unwrap();
        assert_eq!(air(), "pastor");

        // Trocou à mão com o conteúdo no ar: ao sair, fica a escolha da pessoa.
        e.apply(Command::GoLive { item: song, slide: 0 }).unwrap();
        e.apply(Command::SceneProgram { output: "main".into(), scene: "louvor".into() }).unwrap();
        e.apply(Command::ClearText).unwrap();
        assert_eq!(air(), "louvor");

        // Cena apagada sai das regras; com "Usar cenas" desligado nada troca.
        e.apply(Command::DeleteScene { id: "pastor".into() }).unwrap();
        assert_eq!(e.snapshot().scene_set.rule(Trigger::Video, "main").unwrap().leave, Leave::Stay);
        e.apply(Command::UseScenes { on: false }).unwrap();
        e.apply(Command::GoLive { item: song, slide: 0 }).unwrap();
        assert_eq!(air(), "louvor");
        assert!(e.apply(Command::SetSceneRule { rule: Rule { on: Trigger::Song, output: "main".into(), enter: Some("x".into()), leave: Leave::Stay } }).is_err());
    }

    #[test]
    fn scenes_preview_take_and_autos() {
        use crate::scenes::{Auto, Trigger};
        let (e, song) = engine_with_song();
        e.apply(Command::ScenePreview { output: "fora".into(), scene: "pastor".into() }).unwrap();
        let b = e.snapshot().buses[0].clone();
        assert_eq!((b.program.as_str(), b.preview.as_str()), ("projecao", "pastor"));
        e.apply(Command::SetSceneTransition { output: "fora".into(), ms: 800 }).unwrap();
        e.apply(Command::SceneTake { output: "fora".into(), cut: false }).unwrap();
        let b = e.snapshot().buses[0].clone();
        assert_eq!((b.program.as_str(), b.preview.as_str(), b.last_ms), ("pastor", "projecao", 800));
        e.apply(Command::SceneTake { output: "fora".into(), cut: true }).unwrap();
        assert_eq!(e.snapshot().buses[0].last_ms, 0, "corte seco");
        assert!(e.apply(Command::ScenePreview { output: "fora".into(), scene: "nao-existe".into() }).is_err());

        // Automação do jeito antigo (app desatualizado): vira regra.
        assert!(!e.snapshot().scene_set.on, "instalação nova: sem cenas");
        e.apply(Command::UseScenes { on: true }).unwrap();
        let mut sc = e.snapshot().scene_set.get("pastor-projecao").unwrap().clone();
        sc.auto.push(Auto { on: Trigger::Song, output: "fora".into() });
        e.apply(Command::SaveScene { scene: sc }).unwrap();
        e.apply(Command::GoLive { item: song, slide: 0 }).unwrap();
        assert_eq!(e.snapshot().buses[0].program, "pastor-projecao");
        e.apply(Command::SceneProgram { output: "fora".into(), scene: "logo".into() }).unwrap();
        e.apply(Command::Next).unwrap();
        assert_eq!(e.snapshot().buses[0].program, "logo", "passar slide da mesma música não troca a cena");

        // Fica salvo e volta ao abrir de novo.
        e.apply(Command::SetSpeaker { name: " Pr. João ".into() }).unwrap();
        let json = e.db().setting(SCENES_KEY).unwrap().unwrap();
        let set: crate::scenes::SceneSet = serde_json::from_str(&json).unwrap();
        assert_eq!(set.speaker, "Pr. João");

        // Apagar a cena no ar volta a saída para a primeira.
        e.apply(Command::DeleteScene { id: "logo".into() }).unwrap();
        assert_eq!(e.snapshot().buses[0].program, "projecao");
        e.apply(Command::MoveScene { id: "louvor".into(), to: 0 }).unwrap();
        assert_eq!(e.snapshot().scene_set.scenes[0].id, "louvor");
    }

    #[test]
    fn approval_queue_applies_only_when_approved() {
        let e = Engine::new(Db::open_in_memory().unwrap());
        let inner = Command::StageMessage { text: "do celular".into() };
        e.apply(Command::RequestApproval { device: "Celular da Ana".into(), label: "Recado".into(), command: Box::new(inner.clone()) }).unwrap();
        let st = e.snapshot();
        assert_eq!(st.pending.len(), 1);
        assert!(st.stage.message.is_none(), "ainda não foi");
        // Pedir de novo troca o anterior.
        e.apply(Command::RequestApproval { device: "Celular da Ana".into(), label: "Recado 2".into(), command: Box::new(inner) }).unwrap();
        let id = e.snapshot().pending[0].id;
        assert_eq!(e.snapshot().pending.len(), 1);
        e.apply(Command::ApprovePending { id }).unwrap();
        let st = e.snapshot();
        assert!(st.pending.is_empty());
        assert_eq!(st.stage.message.unwrap().text, "do celular");
        assert!(e.apply(Command::ApprovePending { id }).is_err(), "não aplica duas vezes");
        // Recusar só tira da fila.
        e.apply(Command::RequestApproval { device: "x".into(), label: "y".into(), command: Box::new(Command::StageMessage { text: "outro".into() }) }).unwrap();
        let id = e.snapshot().pending[0].id;
        e.apply(Command::RejectPending { id }).unwrap();
        assert!(e.snapshot().pending.is_empty());
        assert_eq!(e.snapshot().stage.message.unwrap().text, "do celular");
        // Pedido dentro de pedido é recusado.
        let nested = Command::RequestApproval { device: "x".into(), label: "y".into(), command: Box::new(Command::ApprovePending { id }) };
        assert!(e.apply(nested).is_err());
    }

    #[test]
    fn songs_follow_text_style() {
        let db = Db::open_in_memory().unwrap();
        let id = db
            .save_song(&crate::model::Song { title: "Te Louvarei".into(), artist: "Ministério".into(), lyrics: "a\nb\nc\nd\ne\n\nf".into(), ..Default::default() })
            .unwrap();
        let mut g = crate::GeneralSettings::default();
        g.text.max_lines = 2;
        g.song_blank_end = true;
        g.save(&db).unwrap();
        let e = Engine::new(db);
        e.apply(Command::AddSong { song_id: id, adhoc: false }).unwrap();
        let item = &e.snapshot().service.items[0];
        let texts: Vec<_> = item.slides.iter().map(|s| s.text.as_str()).collect();
        assert_eq!(texts, vec!["a\nb", "c\nd", "e", "f", ""]);
        assert_eq!(item.slides[0].footer.as_deref(), Some("TE LOUVAREI · MINISTÉRIO"));
        assert_eq!(item.slides[0].footer_kind, FooterKind::SongInfo);
        assert_eq!(item.slides[3].footer_kind, FooterKind::SongInfo, "último com letra");
        assert!(item.slides[1].footer.is_none());
        // Escondido por padrão; a referência da Bíblia aparece.
        let style = crate::style::TextStyle::default();
        assert!(item.slides[0].visible_footer(&style).is_none());
        let mut bible = Slide::new("1:1", "x");
        bible.footer = Some("JOÃO 1:1".into());
        bible.footer_kind = FooterKind::Reference;
        assert_eq!(bible.visible_footer(&style), Some("JOÃO 1:1"));
    }

    #[test]
    fn songs_change_key_for_the_service() {
        let db = Db::open_in_memory().unwrap();
        let cifra = "[Verso]\nD        G/B\nTe louvarei\n\n[Coro]\nBm   A\nno vale";
        let id = db.save_song(&crate::model::Song { title: "T".into(), lyrics: cifra.into(), bpm: 72, ..Default::default() }).unwrap();
        let plain = db.save_song(&crate::model::Song { title: "Sem cifra".into(), lyrics: "a".into(), ..Default::default() }).unwrap();
        let e = Engine::new(db);
        e.apply(Command::AddSong { song_id: id, adhoc: false }).unwrap();
        e.apply(Command::AddSong { song_id: id, adhoc: false }).unwrap();
        e.apply(Command::AddSong { song_id: plain, adhoc: false }).unwrap();
        let st = e.snapshot();
        let (a, b, p) = (&st.service.items[0], &st.service.items[1], &st.service.items[2]);
        assert_eq!(a.slides[0].text, "Te louvarei", "acordes não vão para o telão");
        let meta = a.song.as_ref().unwrap();
        assert_eq!((meta.key.as_str(), meta.play_key.as_str(), meta.bpm), ("D", "", 72), "tom do primeiro acorde");

        e.apply(Command::SetSongKey { item: a.id, key: "E".into() }).unwrap();
        let st = e.snapshot();
        let a2 = &st.service.items[0];
        assert_eq!(a2.slides[0].chords[0].chords, "E        A/C#");
        assert_eq!(a2.slides[1].chords[0].chords, "C#m  B");
        assert_eq!(a2.song.as_ref().unwrap().current_key(), "E");
        assert_eq!(st.service.items[1].slides[0].chords[0].chords, "D        G/B", "o outro item continua");

        // Editar a letra mantém o tom escolhido no culto.
        e.db().save_song(&crate::model::Song { id, title: "T".into(), lyrics: cifra.replace("no vale", "no monte"), ..Default::default() }).unwrap();
        e.apply(Command::RefreshSong { song_id: id }).unwrap();
        let a3 = &e.snapshot().service.items[0];
        assert_eq!(a3.slides[1].text, "no monte");
        assert_eq!(a3.slides[1].chords[0].chords, "C#m  B");

        e.apply(Command::SetSongKey { item: a.id, key: "".into() }).unwrap();
        assert_eq!(e.snapshot().service.items[0].slides[0].chords[0].chords, "D        G/B", "volta ao original");
        assert!(e.apply(Command::SetSongKey { item: a.id, key: "H".into() }).is_err());
        assert!(e.apply(Command::SetSongKey { item: p.id, key: "E".into() }).is_err(), "sem tom não transpõe");
        let _ = b;
    }
}
