//! Servidor de rede do Lumen.
//!
//! - `GET /ws`: WebSocket. O servidor manda o estado completo ao conectar e a
//!   cada mudança, mais as configurações que as telas precisam; o cliente
//!   manda [`lumen_core::Command`] em JSON (ou `ping`, para acertar o relógio).
//!   `?screen=<id>` identifica uma tela pela rede (aparece como conectada).
//! - `GET /media/<arquivo>`: arquivos da pasta de mídia (com Range, para vídeo).
//! - `POST /upload?token=&name=&background=`: o celular pareado manda uma foto,
//!   vídeo ou música (corpo = o arquivo); vai para a biblioteca.
//! - `GET /camera/publish?token=&id=&name=`: WebSocket do celular pareado que
//!   transmite a câmera (cada mensagem binária é um quadro JPEG).
//! - `GET /camera/watch?id=`: WebSocket de quem mostra a câmera; recebe sempre
//!   o quadro mais novo (quem está lento pula quadros, não acumula atraso).
//!   `&fps=15` limita os quadros por segundo (as prévias da janela do operador).
//! - `GET /screen/watch?id=`: igual, com a cópia pequena de um telão aberto (a
//!   prévia da janela do operador). Só atende este computador.
//! - `GET /screen/video?id=&token=`: o telão em H.264 para um celular pareado no modo tela
//!   (`screen.rs`). Também pelo cabo USB.
//! - `GET /` e o resto: a própria interface do Lumen, para TVs, celulares e
//!   outros computadores abrirem uma tela no navegador.
//! - `GET /app`: página para baixar o app Android (o QR do computador aponta
//!   para cá); `GET /app/android.json`: versão publicada; `GET /app/lumen.apk`:
//!   o APK. O app instalado consulta a versão e se atualiza.
//! - `GET /health`, `GET /info`: verificação simples.
//! - Anuncia `_lumen._tcp` na rede local (mDNS) para o app achar o computador.
//!
//! Por enquanto as mensagens são JSON (fácil de depurar). Quando o app Android
//! entrar, o mesmo protocolo passa a ter versão Protobuf.

use axum::{
    body::Body,
    extract::{
        ws::{Message, WebSocket, WebSocketUpgrade},
        ConnectInfo, DefaultBodyLimit, Query, State,
    },
    http::{header, StatusCode, Uri},
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use std::net::IpAddr;

pub use bytes::Bytes;
use futures_util::{SinkExt, StreamExt};
use lumen_core::pairing::Role;
use lumen_core::settings::CameraLink;
use lumen_core::{
    media, stage, Camera, Command, Engine, GeneralSettings, LiveState, MediaItem, MediaKind, OutputConfig, Pairing,
    PerfSettings,
};
use tokio::sync::broadcast;
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    net::SocketAddr,
    path::PathBuf,
    sync::{Arc, Mutex},
    time::{SystemTime, UNIX_EPOCH},
};
pub use tokio::sync::watch;

mod keep;
mod quiz;
pub mod phone;
mod rtc;
mod screen;
mod usb;
pub use screen::{Flow, ScreenFn, ScreenFrame, ScreenLink, ScreenVideo};
pub use usb::PHONE_PORT as USB_PHONE_PORT;

pub const DEFAULT_PORT: u16 = 7070;
pub const SERVICE_TYPE: &str = "_lumen._tcp.local.";

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ServerMsg {
    /// `id`: identificação fixa do computador (não muda com o IP nem com o nome).
    Hello {
        app: String,
        version: String,
        name: String,
        #[serde(default)]
        id: String,
    },
    State { state: Box<LiveState> },
    /// Configurações que as telas usam (desempenho, nome da igreja, saídas).
    /// (`State` e `general` vão em caixa: são bem maiores que as outras mensagens.)
    Settings { perf: Option<PerfSettings>, general: Box<GeneralSettings>, outputs: Vec<OutputConfig> },
    /// Resposta ao `ping`: a hora deste computador, para a tela acertar o
    /// relógio (os vídeos e cronômetros usam a hora do computador).
    Pong { t: f64, now_ms: u64 },
    /// Resposta a um `request` (consultas do app: músicas, Bíblia, mídia).
    Reply {
        id: u64,
        #[serde(skip_serializing_if = "Option::is_none")]
        result: Option<serde_json::Value>,
        #[serde(skip_serializing_if = "Option::is_none")]
        error: Option<String>,
    },
    /// Situação do pareamento deste aparelho. Sem pareamento, só assiste
    /// (recebe o estado), não manda comandos nem consultas.
    Auth {
        required: bool,
        paired: bool,
        /// O que este aparelho pode fazer (Controle remoto › Aparelhos e funções).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        role: Option<Role>,
    },
    /// Aviso só para este aparelho: "Pedro pausou seu vídeo.", "Enviado
    /// para o computador aprovar."
    Notice { text: String },
    /// Código certo: guarde o token e use em `?token=` nas próximas conexões.
    Paired { token: String },
    PairFailed { message: String },
    Error { message: String },
}

#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum ClientMsg {
    Ping { t: f64 },
    /// Pareia este aparelho com o código mostrado no computador.
    Pair {
        pin: String,
        #[serde(default)]
        name: String,
        /// Entra com a função "Só câmera" (celular emprestado). Só tira acesso: quem dá mais é o
        /// computador.
        #[serde(default)]
        camera: bool,
    },
    /// Consulta com resposta (`reply` com o mesmo id).
    Request {
        id: u64,
        method: String,
        #[serde(default)]
        params: serde_json::Value,
    },
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Params {
    query: String,
    reference: String,
    version: String,
    filter: lumen_core::MediaFilter,
    /// `known_media`: arquivos do celular (nome original e tamanho).
    files: Vec<PhoneFile>,
}

#[derive(Deserialize, Default)]
struct PhoneFile {
    name: String,
    size: u64,
}

/// Consultas que não mudam o estado ao vivo. Para mudar, o app manda comandos.
fn request(engine: &Engine, method: &str, params: serde_json::Value) -> Result<serde_json::Value, String> {
    let p: Params = if params.is_null() {
        Params::default()
    } else {
        serde_json::from_value(params).map_err(|e| format!("parâmetros inválidos: {e}"))?
    };
    let db = engine.db();
    let json = |r: Result<serde_json::Value, serde_json::Error>| r.map_err(|e| e.to_string());
    match method {
        "search_songs" => json(serde_json::to_value(db.search_songs(&p.query, 100).map_err(|e| e.to_string())?)),
        "get_song" => {
            let id: i64 = p.query.parse().map_err(|_| "id inválido".to_string())?;
            json(serde_json::to_value(db.get_song(id).map_err(|e| e.to_string())?))
        }
        "bible_versions" => json(serde_json::to_value(db.bible_versions().map_err(|e| e.to_string())?)),
        "bible_lookup" => json(serde_json::to_value(
            lumen_core::reference::lookup(&db, &p.reference, &p.version).map_err(|e| e.to_string())?,
        )),
        // O que o computador já tem (mesmo nome e tamanho): o celular marca e
        // não envia de novo.
        "known_media" => {
            let found: Vec<Option<MediaItem>> = p
                .files
                .iter()
                .take(2000)
                .map(|f| {
                    let kind = MediaKind::from_path(&f.name)?;
                    db.find_media(kind, &media::display_name(&f.name), f.size).ok().flatten()
                })
                .collect();
            json(serde_json::to_value(found))
        }
        "list_media" => json(serde_json::to_value(db.list_media(p.filter, &p.query).map_err(|e| e.to_string())?)),
        "list_presentations" => json(serde_json::to_value(db.list_presentations(&p.query).map_err(|e| e.to_string())?)),
        _ => Err(format!("consulta desconhecida: {method}")),
    }
}

/// Um arquivo da interface (HTML, JS, CSS...).
pub struct Asset {
    pub bytes: Vec<u8>,
    pub mime: String,
}

/// Procura um arquivo da interface pelo caminho (sem a barra inicial).
pub type AssetFn = Arc<dyn Fn(&str) -> Option<Asset> + Send + Sync>;

/// Avisa quem usa o servidor que chegou um arquivo do celular (o computador
/// gera a miniatura e descobre a duração).
pub type UploadFn = Arc<dyn Fn(&MediaItem) + Send + Sync>;
/// Chamado quando um celular manda uma apresentação (já convertida e guardada).
pub type PresentationFn = Arc<dyn Fn(&lumen_core::present::Presentation) + Send + Sync>;
/// As telas mudaram por um aparelho (celular entrou no modo tela).
pub type OutputsFn = Arc<dyn Fn(&[OutputConfig]) + Send + Sync>;
/// Câmera do celular em H.264 (quem abre o vídeo é o programa, com o ffmpeg).
pub trait VideoSink: Send {
    /// Começa (ou recomeça, se o celular girou ou mudou a qualidade). `false`: não abriu.
    fn start(&mut self, format: VideoFormat) -> bool;
    /// Um quadro (Annex B, com SPS e PPS antes de cada quadro inteiro). Não pode demorar.
    fn push(&mut self, frame: Bytes);
    /// Não está conseguindo abrir o vídeo.
    fn failed(&self) -> bool;
    /// Passa a esperar o vídeo por SRT (UDP), em vez dos quadros pelo WebSocket. `None`: não dá.
    fn listen(&mut self, _format: VideoFormat) -> Option<SrtOffer> {
        None
    }
}

/// Onde o celular manda o vídeo por SRT: a porta deste computador e a senha.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct SrtOffer {
    pub port: u16,
    pub key: String,
}

/// O que o celular avisa antes do primeiro quadro.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub struct VideoFormat {
    pub width: u32,
    pub height: u32,
    /// Quanto girar para ficar em pé (graus, sentido horário).
    #[serde(default)]
    pub rotation: u32,
    /// O celular quer mandar por SRT.
    #[serde(default)]
    pub srt: bool,
    /// Em que os quadros vêm comprimidos (só o WebRTC usa VP8).
    #[serde(skip)]
    pub codec: VideoCodec,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum VideoCodec {
    #[default]
    H264,
    Vp8,
}

/// O pedido de ligação WebRTC do celular: a oferta dele, o endereço em que ele acha este computador e
/// o tamanho (em pé) da imagem que vai mandar.
#[derive(Deserialize)]
struct Offer {
    webrtc: OfferBody,
}

#[derive(Deserialize)]
struct OfferBody {
    offer: String,
    host: std::net::IpAddr,
    width: u32,
    height: u32,
}

impl VideoFormat {
    fn valid(&self) -> bool {
        let side = |n: u32| (64..=3840).contains(&n) && n.is_multiple_of(2);
        side(self.width) && side(self.height) && matches!(self.rotation, 0 | 90 | 180 | 270)
    }
}

/// Recebe o id da câmera e o canal das cópias em JPEG (prévias, telas pela rede).
pub type DecoderFn = Arc<dyn Fn(&str, watch::Sender<Bytes>) -> Box<dyn VideoSink> + Send + Sync>;
/// Algo que o operador deve saber aconteceu na rede (central de notificações).
pub type EventFn = Arc<dyn Fn(NetEvent) + Send + Sync>;

/// O que acontece na rede e vira notificação no programa.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NetEvent {
    /// Um aparelho pareado conectou: nome e função.
    DeviceIn { name: String, role: String },
    DeviceOut { name: String, role: String },
    /// Tela pela rede (TV, outro computador, celular no modo tela), pelo id.
    ScreenIn { id: String },
    ScreenOut { id: String },
    /// Um celular novo pareou com o PIN.
    Paired { name: String },
    /// Alguém errou o PIN.
    PinRefused { name: String },
}

/// Foto projetada do celular: tamanho máximo e quanto se espera por ela.
const MAX_PHOTO: u64 = 200 * 1024 * 1024;
const PHOTO_WAIT: std::time::Duration = std::time::Duration::from_secs(120);

/// Tamanho máximo de um arquivo enviado pelo celular.
pub const MAX_UPLOAD: u64 = 4 * 1024 * 1024 * 1024;
/// Tamanho máximo de um quadro da câmera.
const MAX_FRAME: usize = 3 * 1024 * 1024;

/// O APK do app Android que este computador distribui.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct AndroidRelease {
    pub version_code: u64,
    pub version_name: String,
    pub size: u64,
    #[serde(skip)]
    pub file: PathBuf,
}

/// Lê a pasta gerada pelo Gradle (`output-metadata.json` + o APK).
pub fn android_release(dir: &std::path::Path) -> Option<AndroidRelease> {
    let meta: serde_json::Value = serde_json::from_slice(&std::fs::read(dir.join("output-metadata.json")).ok()?).ok()?;
    if meta["applicationId"].as_str() != Some("app.lumen.remote") {
        return None;
    }
    let el = meta["elements"].as_array()?.first()?;
    let name = el["outputFile"].as_str()?;
    if name.contains('/') || name.contains('\\') || !name.ends_with(".apk") {
        return None;
    }
    let file = dir.join(name);
    let size = std::fs::metadata(&file).ok()?.len();
    Some(AndroidRelease {
        version_code: el["versionCode"].as_u64()?,
        version_name: el["versionName"].as_str().unwrap_or("").to_string(),
        size,
        file,
    })
}

pub struct Config {
    /// Nome deste computador na rede.
    pub name: String,
    /// 0 = porta livre.
    pub port: u16,
    /// `0.0.0.0` (rede toda) ou `127.0.0.1` (só este computador: as janelas
    /// daqui ainda usam o servidor para as câmeras).
    pub bind: std::net::IpAddr,
    pub announce: bool,
    /// Pasta de mídia servida em `/media`.
    pub media_dir: Option<PathBuf>,
    /// A interface web; sem ela, só o WebSocket funciona.
    pub assets: Option<AssetFn>,
    pub on_upload: Option<UploadFn>,
    pub on_presentation: Option<PresentationFn>,
    pub on_outputs: Option<OutputsFn>,
    pub on_event: Option<EventFn>,
    /// Sem ele, o celular manda a câmera em JPEG.
    pub decoder: Option<DecoderFn>,
    /// Sem ele, o celular no modo tela abre a página, como as TVs.
    pub screen_video: Option<ScreenFn>,
    /// Pasta com o APK do app (veja [`android_release`]).
    pub android: Option<PathBuf>,
    /// O programa `adb`, para a câmera pelo cabo USB. Sem ele, não há cabo.
    pub adb: Option<std::ffi::OsString>,
}

impl Config {
    pub fn new(name: &str, port: u16) -> Self {
        Self { name: name.into(), port, bind: std::net::Ipv4Addr::UNSPECIFIED.into(), announce: false, media_dir: None, assets: None, on_upload: None, on_presentation: None, on_outputs: None, on_event: None, decoder: None, screen_video: None, android: None, adb: None }
    }
}

/// Mantém o servidor e o anúncio mDNS vivos enquanto existir.
pub struct ServerHandle {
    pub addr: SocketAddr,
    /// Porta só do quiz, em 127.0.0.1: o túnel do link público aponta para cá.
    pub quiz_addr: SocketAddr,
    /// Porta que o cabo USB alcança (só a câmera).
    pub usb_addr: Option<SocketAddr>,
    usb_tasks: Vec<tokio::task::JoinHandle<()>>,
    _mdns: Option<mdns_sd::ServiceDaemon>,
    task: tokio::task::JoinHandle<()>,
    /// Porta do quiz e a conferência de quem saiu da página.
    quiz_tasks: [tokio::task::JoinHandle<()>; 2],
    settings: Arc<watch::Sender<u64>>,
    screens: Screens,
    hub: AppState,
}

impl ServerHandle {
    /// Endereço público do quiz (túnel ligado) ou `None` (o da rede). O QR das telas segue.
    pub fn set_quiz_public_url(&self, url: Option<String>) {
        if let Ok(mut u) = self.hub.quiz.public_url.lock() {
            *u = url;
        }
    }

    /// O link público está sendo criado: as telas pela rede mostram "Preparando o link…".
    pub fn set_quiz_preparing(&self, on: bool) {
        self.hub.quiz.preparing.store(on, std::sync::atomic::Ordering::Relaxed);
    }

    /// Avisa as telas que desempenho, configurações gerais ou saídas mudaram.
    pub fn settings_changed(&self) {
        self.settings.send_modify(|v| *v += 1);
    }

    /// Telas pela rede conectadas agora: id → quantos aparelhos.
    pub fn connected(&self) -> HashMap<String, usize> {
        self.screens.lock().map(|m| m.clone()).unwrap_or_default()
    }

    /// As telas de celular em vídeo agora: por onde vão e a altura da imagem.
    pub fn screen_links(&self) -> HashMap<String, ScreenLink> {
        self.hub.screen_links.lock().map(|m| m.clone()).unwrap_or_default()
    }

    /// Câmera deste computador (webcam, placa de captura): aparece junto com
    /// as dos celulares. Cada valor novo no canal é um quadro JPEG.
    pub fn add_camera(&self, id: &str, name: &str, frames: watch::Receiver<Bytes>) {
        let conn = CONN.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        if let Ok(mut m) = self.hub.cameras.lock() {
            m.insert(id.into(), Feed { name: name.into(), frames, tx: None, conn, status: None, control: None });
        }
        self.hub.cameras_changed();
    }

    /// Os celulares transmitindo agora, com o que cada um contou.
    pub fn phones(&self) -> Vec<phone::Phone> {
        let Ok(m) = self.hub.cameras.lock() else { return vec![] };
        let mut list: Vec<phone::Phone> = m
            .iter()
            .filter(|(_, f)| f.control.is_some())
            .map(|(id, f)| phone::Phone { id: id.clone(), name: f.name.clone(), status: f.status.clone() })
            .collect();
        list.sort_by(|a, b| a.name.cmp(&b.name).then(a.id.cmp(&b.id)));
        list
    }

    /// Manda uma ordem ao celular `id`. `false`: ele não está conectado.
    pub fn control_phone(&self, id: &str, order: phone::PhoneControl) -> bool {
        let Ok(m) = self.hub.cameras.lock() else { return false };
        m.get(id).and_then(|f| f.control.as_ref()).is_some_and(|c| c.send(order).is_ok())
    }

    /// Cópia de um telão aberto, para a prévia da janela do operador (`None` = fechou).
    pub fn set_mirror(&self, id: &str, frames: Option<watch::Receiver<Bytes>>) {
        if let Ok(mut m) = self.hub.mirrors.lock() {
            match frames {
                Some(f) => m.insert(id.into(), f),
                None => m.remove(id),
            };
        }
    }

    /// Quadros JPEG de uma câmera (celular ou deste computador).
    pub fn camera_frames(&self, id: &str) -> Option<watch::Receiver<Bytes>> {
        self.hub.cameras.lock().ok()?.get(id).map(|f| f.frames.clone())
    }

    pub fn remove_camera(&self, id: &str) {
        let removed = self.hub.cameras.lock().map(|mut m| m.remove(id).is_some()).unwrap_or(false);
        if removed {
            self.hub.cameras_changed();
        }
    }
}

impl Drop for ServerHandle {
    fn drop(&mut self) {
        self.task.abort();
        for t in self.quiz_tasks.iter().chain(&self.usb_tasks) {
            t.abort();
        }
        // As câmeras deste servidor somem do estado ao vivo.
        if let Ok(mut m) = self.hub.cameras.lock() {
            m.clear();
        }
        self.hub.cameras_changed();
        if let Some(m) = self._mdns.take() {
            let _ = m.shutdown();
        }
    }
}

type Screens = Arc<Mutex<HashMap<String, usize>>>;

/// Uma câmera de celular transmitindo agora.
struct Feed {
    name: String,
    /// Último quadro (JPEG). Quem assiste observa este canal.
    frames: watch::Receiver<Bytes>,
    /// Do celular: guardado para quem assiste continuar se ele só reconectar.
    tx: Option<watch::Sender<Bytes>>,
    /// Conexão dona (o mesmo celular reconectando substitui a anterior).
    conn: u64,
    /// Do celular: como ele está e por onde receber ordens.
    status: Option<phone::PhoneStatus>,
    control: Option<tokio::sync::mpsc::UnboundedSender<phone::PhoneControl>>,
}

type Cameras = Arc<Mutex<HashMap<String, Feed>>>;
type Owners = Arc<Mutex<HashMap<String, (Option<String>, String)>>>;

#[derive(Clone)]
struct AppState {
    engine: Arc<Engine>,
    name: String,
    /// Identificação fixa deste computador ([`lumen_core::pairing::server_id`]).
    id: String,
    settings: watch::Receiver<u64>,
    /// Para avisar as telas quando o próprio servidor muda as saídas.
    settings_tx: Arc<watch::Sender<u64>>,
    screens: Screens,
    assets: Option<AssetFn>,
    /// Tentativas erradas de código: (quantas, início da janela).
    fails: Arc<Mutex<(u32, u64)>>,
    media_dir: Option<PathBuf>,
    on_upload: Option<UploadFn>,
    on_presentation: Option<PresentationFn>,
    on_outputs: Option<OutputsFn>,
    on_event: Option<EventFn>,
    decoder: Option<DecoderFn>,
    screen_video: Option<ScreenFn>,
    /// Por onde vai o vídeo de cada tela de celular.
    screen_links: Arc<Mutex<HashMap<String, ScreenLink>>>,
    cameras: Cameras,
    /// Cópias dos telões abertos (JPEG), pelo id da saída.
    mirrors: Arc<Mutex<HashMap<String, watch::Receiver<Bytes>>>>,
    android: Option<PathBuf>,
    /// Quem pôs cada mídia no ar: arquivo → (token, nome do aparelho).
    owners: Owners,
    /// Avisos para um aparelho: (token, texto).
    notices: broadcast::Sender<(String, String)>,
    /// Quiz: quem está com a página aberta e o endereço público.
    quiz: Arc<quiz::People>,
    /// Cópias do que está sendo projetado direto do celular.
    copies: keep::Copies,
    /// Porta deste servidor (o player lê as cópias por ela).
    port: u16,
}

/// O que fazer com um comando vindo de um aparelho.
/// Registra o fim de uma conexão, saia ela por onde sair, e avisa o programa.
struct Bye {
    screen: Option<String>,
    /// Aparelho pareado: nome e função.
    who: Option<(String, String)>,
    on_event: Option<EventFn>,
}

impl Bye {
    fn emit(&self, ev: NetEvent) {
        if let Some(cb) = &self.on_event {
            cb(ev);
        }
    }

    /// Conectou: tela pela rede ou aparelho pareado.
    fn hello(&self) {
        match (&self.screen, &self.who) {
            (Some(id), _) => self.emit(NetEvent::ScreenIn { id: id.clone() }),
            (None, Some((name, role))) => self.emit(NetEvent::DeviceIn { name: name.clone(), role: role.clone() }),
            _ => {}
        }
    }
}

impl Drop for Bye {
    fn drop(&mut self) {
        match &self.screen {
            Some(s) => tracing::debug!(target: "lumen::rede", "desconectou: tela “{s}”"),
            None => tracing::debug!(target: "lumen::rede", "desconectou: aparelho"),
        }
        match (&self.screen, &self.who) {
            (Some(id), _) => self.emit(NetEvent::ScreenOut { id: id.clone() }),
            (None, Some((name, role))) => self.emit(NetEvent::DeviceOut { name: name.clone(), role: role.clone() }),
            _ => {}
        }
    }
}

enum Gate {
    Apply(Command),
    /// Vai para a fila de aprovação do computador.
    Pending(Command),
    Deny(String),
}

const MAX_FAILS: u32 = 5;
const FAIL_WINDOW_MS: u64 = 60_000;
const NOT_PAIRED: &str = "Este aparelho não está autorizado. Digite o PIN que aparece no Lumen (Configurações › Controle remoto).";

impl AppState {
    fn pairing(&self) -> Pairing {
        Pairing::load(&self.engine.db()).unwrap_or_default()
    }

    fn authorized(&self, token: Option<&str>) -> bool {
        self.pairing().valid(token)
    }

    /// Quem é este computador (primeira mensagem da conexão e `/info`).
    fn hello(&self) -> ServerMsg {
        ServerMsg::Hello { app: "lumen".into(), version: env!("CARGO_PKG_VERSION").into(), name: self.name.clone(), id: self.id.clone() }
    }

    /// Situação deste aparelho: pareado e com qual função.
    fn auth(&self, token: &Option<String>) -> ServerMsg {
        let p = self.pairing();
        let paired = p.valid(token.as_deref());
        let role = paired.then(|| p.role(token.as_deref(), self.general().remote.default_role));
        ServerMsg::Auth { required: p.require, paired, role }
    }

    fn general(&self) -> GeneralSettings {
        GeneralSettings::load(&self.engine.db()).unwrap_or_default()
    }

    /// Função e nome do aparelho.
    fn who(&self, token: Option<&str>, g: &GeneralSettings) -> (Role, String) {
        let p = self.pairing();
        let name = p.device(token).map(|d| d.name.clone()).unwrap_or_else(|| "Um celular".into());
        (p.role(token, g.remote.default_role), name)
    }

    /// O celular entrou no modo tela: acha ou cria a tela dele em "Telas e
    /// saídas" (tela pela rede), com a função escolhida nele, e a devolve. O id
    /// vem do celular (fixo por aparelho) e sempre começa com `cel-`, para um
    /// aparelho nunca mexer nas telas criadas no computador.
    fn register_screen(&self, token: &Option<String>, params: serde_json::Value) -> Result<serde_json::Value, String> {
        #[derive(Deserialize)]
        struct P {
            id: String,
            role: lumen_core::OutputRole,
            #[serde(default)]
            name: String,
        }
        let p: P = serde_json::from_value(params).map_err(|e| format!("parâmetros inválidos: {e}"))?;
        let ok = p.id.len() <= 32
            && p.id.strip_prefix("cel-").is_some_and(|r| !r.is_empty() && r.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'));
        if !ok {
            return Err("id de tela inválido".into());
        }
        // Antes de pegar o banco (pairing() também o usa).
        let paired_name = self.pairing().device(token.as_deref()).map(|d| d.name.trim().to_string()).filter(|n| !n.is_empty());
        let db = self.engine.db();
        let before = stage::load_outputs(&db).map_err(|e| e.to_string())?;
        let mut list = before.clone();
        match list.iter_mut().find(|o| o.id == p.id) {
            // Já existe: o nome e os ajustes do operador ficam; a função segue o celular.
            Some(o) => {
                o.role = p.role;
                o.network = true;
                o.monitor = None;
                o.auto_open = false;
            }
            None => {
                let name = paired_name
                    .or_else(|| Some(p.name.trim().to_string()).filter(|n| !n.is_empty()))
                    .unwrap_or_else(|| "Celular".into());
                list.push(OutputConfig {
                    id: p.id.clone(),
                    name,
                    role: p.role,
                    monitor: None,
                    auto_open: false,
                    network: true,
                    // Igual ao telão: com as cenas, se ele as segue.
                    scenes: p.role == stage::OutputRole::Presentation && list.iter().any(|o| o.id == "main" && o.scenes),
                    ..Default::default()
                });
            }
        }
        let now = if list != before {
            stage::save_outputs(&db, &list).map_err(|e| e.to_string())?;
            let now = stage::load_outputs(&db).map_err(|e| e.to_string())?;
            drop(db);
            tracing::debug!(target: "lumen::rede", "{} virou a tela “{}” ({:?})", self.device_label(token, &None), p.id, p.role);
            self.settings_tx.send_modify(|v| *v += 1);
            if let Some(cb) = &self.on_outputs {
                cb(&now);
            }
            now
        } else {
            list
        };
        let out = now.into_iter().find(|o| o.id == p.id).ok_or("a tela não foi criada")?;
        serde_json::to_value(out).map_err(|e| e.to_string())
    }

    /// Nome e função do aparelho, para o registro de depuração.
    fn device_label(&self, token: &Option<String>, screen: &Option<String>) -> String {
        if let Some(s) = screen {
            return format!("tela “{s}”");
        }
        let p = self.pairing();
        if !p.valid(token.as_deref()) {
            return "aparelho não pareado".into();
        }
        let (role, name) = self.who(token.as_deref(), &self.general());
        format!("“{name}” ({})", role.label())
    }

    /// Nome e função do aparelho, se ele está pareado.
    fn paired(&self, token: &Option<String>) -> Option<(String, String)> {
        let name = self.pairing().device(token.as_deref())?.name.clone();
        let (role, _) = self.who(token.as_deref(), &self.general());
        Some((name, role.label().to_string()))
    }

    /// `gate`, registrando a decisão no modo de depuração.
    /// Aplica o comando de um celular, conforme a função dele.
    fn run(&self, token: &Option<String>, screen: &Option<String>, cmd: Command, out: &mut Vec<ServerMsg>) {
        match self.gate_logged(token, screen, cmd) {
            Gate::Apply(cmd) => {
                if let Err(e) = self.engine.apply(cmd) {
                    out.push(ServerMsg::Error { message: e.to_string() });
                }
            }
            Gate::Pending(cmd) => match self.engine.apply(cmd) {
                Ok(()) => out.push(ServerMsg::Notice { text: "Enviado. Vai ao ar quando o computador aprovar.".into() }),
                Err(e) => out.push(ServerMsg::Error { message: e.to_string() }),
            },
            Gate::Deny(message) => out.push(ServerMsg::Error { message }),
        }
    }

    fn gate_logged(&self, token: &Option<String>, screen: &Option<String>, cmd: Command) -> Gate {
        let what = tracing::enabled!(target: "lumen::rede", tracing::Level::DEBUG)
            .then(|| lumen_core::engine::describe_command(&cmd));
        let g = self.gate(token, cmd);
        if let Some(what) = what {
            let verdict = match &g {
                Gate::Apply(_) => "liberado".to_string(),
                Gate::Pending(_) => "vai para a aprovação do computador".into(),
                Gate::Deny(m) => format!("NEGADO: {m}"),
            };
            tracing::debug!(target: "lumen::rede", "comando de {}: {what} → {verdict}", self.device_label(token, screen));
        }
        g
    }

    /// Confere um comando de aparelho: função, aprovação e mídia de outros.
    fn gate(&self, token: &Option<String>, cmd: Command) -> Gate {
        let g = self.general();
        let (role, name) = self.who(token.as_deref(), &g);
        let st = self.engine.snapshot();
        if matches!(cmd, Command::RequestApproval { .. }) || !role.allows(&cmd, &st) {
            return Gate::Deny(format!(
                "Sua função ({}) não permite isso. O operador muda em Configurações › Controle remoto.",
                role.label()
            ));
        }
        let sends = matches!(cmd, Command::SetMediaLayer { .. } | Command::ShowRemote { .. } | Command::ShowCamera { .. } | Command::ShowPresentation { .. });
        if sends && !role.can_send_media() {
            return Gate::Deny(format!("Sua função ({}) não projeta mídia.", role.label()));
        }
        // Mexer na mídia que outro aparelho pôs no ar.
        if let Some(verb) = media_verb(&cmd) {
            let owner = st
                .live_media
                .as_ref()
                .and_then(|m| self.owners.lock().ok()?.get(&m.file).cloned().map(|o| (o, m.kind)));
            if let Some(((owner_token, _), kind)) = owner.filter(|((t, _), _)| t != token) {
                if role != Role::Admin && !g.remote.control_others {
                    return Gate::Deny("Só quem enviou pode mexer nesta mídia.".into());
                }
                if g.remote.notify_sender {
                    if let Some(t) = owner_token {
                        let what = if kind == MediaKind::Image { "sua foto" } else { "seu vídeo" };
                        let _ = self.notices.send((t, format!("{name} {verb} {what}.")));
                    }
                }
            }
        }
        if let Command::SetMediaLayer { media_id, .. } = &cmd {
            if let (Ok(m), Ok(mut owners)) = (self.engine.db().get_media(*media_id), self.owners.lock()) {
                owners.insert(m.file, (token.clone(), name.clone()));
            }
        }
        if let (Command::ShowRemote { source, .. }, Ok(mut owners)) = (&cmd, self.owners.lock()) {
            owners.insert(source.clone(), (token.clone(), name.clone()));
        }
        if sends && role != Role::Admin && !g.remote.project_without_approval {
            let label = self.label(&cmd);
            return Gate::Pending(Command::RequestApproval { device: name, label, command: Box::new(cmd) });
        }
        Gate::Apply(cmd)
    }

    /// O que vai ao ar, para o operador decidir: "Vídeo: Batismo".
    fn label(&self, cmd: &Command) -> String {
        match cmd {
            Command::SetMediaLayer { media_id, .. } => match self.engine.db().get_media(*media_id) {
                Ok(m) => format!(
                    "{}: {}",
                    match m.kind {
                        MediaKind::Image => "Foto",
                        MediaKind::Video => "Vídeo",
                        MediaKind::Audio => "Música",
                    },
                    m.name
                ),
                Err(_) => "Mídia".into(),
            },
            Command::ShowRemote { kind, name, .. } => {
                let what = match kind {
                    MediaKind::Image => "Foto",
                    MediaKind::Video => "Vídeo",
                    MediaKind::Audio => "Música",
                };
                format!("{what} do celular: {name}")
            }
            Command::ShowCamera { id } => {
                let name = self.cameras.lock().ok().and_then(|m| m.get(id).map(|f| f.name.clone()));
                format!("Câmera: {}", name.unwrap_or_else(|| id.clone()))
            }
            Command::ShowPresentation { id, .. } => match self.engine.db().get_presentation(*id) {
                Ok(p) => format!("Apresentação: {}", p.title),
                Err(_) => "Apresentação".into(),
            },
            _ => "Pedido".into(),
        }
    }

    /// Publica a lista de câmeras no estado ao vivo (o operador vê e escolhe).
    fn cameras_changed(&self) {
        let mut list: Vec<Camera> = match self.cameras.lock() {
            Ok(m) => m.iter().map(|(id, f)| Camera { id: id.clone(), name: f.name.clone() }).collect(),
            Err(_) => return,
        };
        list.sort_by(|a, b| a.name.cmp(&b.name).then(a.id.cmp(&b.id)));
        self.engine.set_cameras(list);
    }

    /// Tenta parear. Muitas tentativas erradas bloqueiam por um minuto
    /// (para ninguém descobrir o código tentando todos).
    fn pair(&self, pin: &str, name: &str, camera: bool) -> Result<String, String> {
        let now = now_ms();
        let mut fails = self.fails.lock().map_err(|_| "erro interno".to_string())?;
        if now.saturating_sub(fails.1) > FAIL_WINDOW_MS {
            *fails = (0, now);
        }
        if fails.0 >= MAX_FAILS {
            return Err("Muitas tentativas erradas. Espere um minuto e tente de novo.".into());
        }
        let db = self.engine.db();
        let mut p = Pairing::load(&db).map_err(|e| e.to_string())?;
        match p.pair(pin, name, now) {
            Some(token) => {
                if camera {
                    p.set_role(&token, Some(Role::Camera));
                }
                p.save(&db).map_err(|e| e.to_string())?;
                *fails = (0, now);
                Ok(token)
            }
            None => {
                fails.0 += 1;
                Err("PIN errado. Confira em Configurações › Controle remoto, no computador.".into())
            }
        }
    }
}

/// Verbo do aviso a quem enviou ("Pedro pausou seu vídeo"), se o comando
/// mexe na foto/vídeo no ar.
fn media_verb(cmd: &Command) -> Option<&'static str> {
    Some(match cmd {
        Command::MediaPause { audio: false } => "pausou",
        Command::MediaPlay { audio: false } => "continuou",
        Command::MediaSeek { audio: false, .. } => "mudou a posição de",
        Command::MediaVolume { audio: false, .. } => "mudou o volume de",
        Command::MediaMute { muted: true, audio: false } => "tirou o som de",
        Command::MediaMute { muted: false, audio: false } => "ligou o som de",
        Command::ClearMedia | Command::ClearLive => "tirou do telão",
        Command::SetMediaLayer { .. } | Command::ShowRemote { .. } => "trocou",
        _ => return None,
    })
}

/// Foto projetada do celular: o telão precisa dela inteira, então o computador a busca lá e guarda
/// uma cópia passageira. Devolve o comando com o nome da cópia (vazio se não deu).
async fn fetch_photo(dir: Option<PathBuf>, from: IpAddr, source: String, name: String) -> Command {
    let mut file = String::new();
    if let (Some(dir), Some(url)) = (dir, lumen_core::remote::register(from, &source).and_then(|f| lumen_core::remote::url(&f))) {
        let ext = url.rsplit('/').next().filter(|e| MediaKind::from_path(&format!("x.{e}")) == Some(MediaKind::Image));
        let copy = format!("{}{}.{}", lumen_core::remote::TEMP_PREFIX, uuid::Uuid::new_v4().simple(), ext.unwrap_or("jpg"));
        let path = dir.join(&copy);
        match tokio::time::timeout(PHOTO_WAIT, download(&url, &path)).await {
            Ok(Ok(())) => {
                if let Some(old) = lumen_core::remote::keep_temp(&copy) {
                    let _ = tokio::fs::remove_file(dir.join(old)).await;
                }
                file = copy;
            }
            failed => {
                tracing::warn!("foto do celular não chegou: {failed:?}");
                let _ = tokio::fs::remove_file(&path).await;
            }
        }
    }
    Command::ShowRemote { kind: MediaKind::Image, source: file, name: lumen_core::engine::clip(&name, 120), duration_ms: 0 }
}

/// Pede `http://endereço/caminho` (o servidor do app), de `from` em diante. Devolve a conexão já no
/// começo do conteúdo e o tamanho que falta vir.
async fn phone_get(url: &str, from: u64) -> std::io::Result<(tokio::io::BufReader<tokio::net::TcpStream>, u64)> {
    use tokio::io::{AsyncBufReadExt, AsyncWriteExt};
    let bad = |m: &str| std::io::Error::other(m.to_string());
    let (host, rest) = url.strip_prefix("http://").and_then(|u| u.split_once('/')).ok_or_else(|| bad("endereço"))?;
    let mut sock = tokio::io::BufReader::new(tokio::net::TcpStream::connect(host).await?);
    let range = if from > 0 { format!("Range: bytes={from}-\r\n") } else { String::new() };
    sock.write_all(format!("GET /{rest} HTTP/1.1\r\nHost: {host}\r\n{range}Connection: close\r\n\r\n").as_bytes()).await?;
    let mut line = String::new();
    sock.read_line(&mut line).await?;
    if line.split_whitespace().nth(1) != Some(if from > 0 { "206" } else { "200" }) {
        return Err(bad("o celular não entregou"));
    }
    let mut size = None;
    loop {
        line.clear();
        if sock.read_line(&mut line).await? == 0 || line.trim().is_empty() {
            break;
        }
        if let Some((k, v)) = line.split_once(':') {
            if k.eq_ignore_ascii_case("content-length") {
                size = v.trim().parse::<u64>().ok();
            }
        }
    }
    Ok((sock, size.ok_or_else(|| bad("sem tamanho"))?))
}

/// Baixa a foto do celular para `path`.
async fn download(url: &str, path: &std::path::Path) -> std::io::Result<()> {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let bad = |m: &str| std::io::Error::other(m.to_string());
    let (sock, size) = phone_get(url, 0).await?;
    if !(1..=MAX_PHOTO).contains(&size) {
        return Err(bad("tamanho"));
    }
    let mut file = tokio::fs::File::create(path).await?;
    let got = tokio::io::copy(&mut sock.take(size), &mut file).await?;
    file.flush().await?;
    if got != size {
        return Err(bad("chegou pela metade"));
    }
    Ok(())
}

/// Vídeo ou música que fica no celular: guarda o endereço e põe o nome no lugar, antes de o comando ir ao
/// registro, aos pedidos de aprovação e ao estado.
fn own_video(cmd: Command, from: IpAddr) -> Command {
    match cmd {
        Command::ShowRemote { kind, source, name, duration_ms } => {
            // A foto é buscada antes (`fetch_photo`); o motor confere o nome.
            let source = match kind {
                MediaKind::Image => source,
                _ => lumen_core::remote::register(from, &source).unwrap_or_default(),
            };
            Command::ShowRemote { kind, source, name: lumen_core::engine::clip(&name, 120), duration_ms }
        }
        c => c,
    }
}

fn router(st: AppState) -> Router {
    let mut r = Router::new()
        .route("/ws", get(ws_handler))
        .route("/health", get(|| async { "ok" }))
        .route("/info", get(info))
        .route("/upload", post(upload).layer(DefaultBodyLimit::disable()))
        .route("/upload/presentation", post(upload_presentation).layer(DefaultBodyLimit::disable()))
        .route("/camera/publish", get(camera_publish))
        .route("/camera/watch", get(camera_watch))
        .route("/screen/watch", get(screen_watch))
        .route("/screen/video", get(screen::by_wifi))
        .route("/phone/{id}", get(keep::serve))
        .merge(quiz::routes())
        .route("/app", get(app_page))
        .route("/app/android.json", get(app_info))
        .route("/app/lumen.apk", get(app_apk));
    if let Some(dir) = st.media_dir.clone() {
        r = r.nest_service("/media", tower_http::services::ServeDir::new(dir).fallback(get(phone_media)));
    }
    r.fallback(get(asset)).with_state(st)
}

/// Vídeo que fica no celular: a tela pela rede vai buscá-lo lá.
async fn phone_media(uri: Uri) -> Response {
    let file = uri.path().trim_start_matches('/').replace("%3A", ":");
    match lumen_core::remote::url(&file) {
        Some(url) => axum::response::Redirect::temporary(&url).into_response(),
        None => StatusCode::NOT_FOUND.into_response(),
    }
}

/// Sobe o servidor em `0.0.0.0:port` e anuncia na rede.
pub async fn start(engine: Arc<Engine>, cfg: Config) -> anyhow::Result<ServerHandle> {
    let listener = tokio::net::TcpListener::bind((cfg.bind, cfg.port)).await?;
    let addr = listener.local_addr()?;
    let (settings, settings_rx) = watch::channel(0u64);
    let settings = Arc::new(settings);
    let screens: Screens = Arc::default();
    let id = lumen_core::pairing::server_id(&engine.db())?;
    // Cópias passageiras que sobraram da última vez.
    for entry in cfg.media_dir.iter().filter_map(|d| std::fs::read_dir(d).ok()).flatten().flatten() {
        if entry.file_name().to_string_lossy().starts_with(lumen_core::remote::TEMP_PREFIX) {
            let _ = std::fs::remove_file(entry.path());
        }
    }
    let st = AppState {
        engine,
        name: cfg.name.clone(),
        id: id.clone(),
        settings: settings_rx,
        settings_tx: settings.clone(),
        screens: screens.clone(),
        assets: cfg.assets,
        fails: Arc::default(),
        media_dir: cfg.media_dir,
        on_upload: cfg.on_upload,
        on_presentation: cfg.on_presentation,
        on_outputs: cfg.on_outputs,
        on_event: cfg.on_event,
        decoder: cfg.decoder,
        screen_video: cfg.screen_video,
        screen_links: Arc::default(),
        cameras: Arc::default(),
        mirrors: Arc::default(),
        android: cfg.android,
        owners: Arc::default(),
        notices: broadcast::channel(16).0,
        quiz: Arc::default(),
        copies: Arc::default(),
        port: addr.port(),
    };
    let hub = st.clone();
    // Porta só do quiz (link público): só neste computador, quem chega é o túnel.
    let quiz_listener = tokio::net::TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, 0)).await?;
    let quiz_addr = quiz_listener.local_addr()?;
    let quiz_app = quiz::public_router(st.clone());
    let quiz_tasks = [
        tokio::spawn(async move {
            if let Err(e) = axum::serve(quiz_listener, quiz_app).await {
                tracing::error!("porta do quiz parou: {e}");
            }
        }),
        {
            let st = st.clone();
            tokio::spawn(async move {
                loop {
                    tokio::time::sleep(std::time::Duration::from_secs(1)).await;
                    let st = st.clone();
                    let _ = tokio::task::spawn_blocking(move || st.quiz.prune(&st.engine)).await;
                }
            })
        },
    ];
    let (usb_addr, usb_tasks) = match cfg.adb {
        Some(adb) => {
            let (addr, tasks) = usb::start(st.clone(), adb).await?;
            (Some(addr), Vec::from(tasks))
        }
        None => (None, vec![]),
    };
    let app = router(st);
    let task = tokio::spawn(async move {
        if let Err(e) = axum::serve(listener, app.into_make_service_with_connect_info::<SocketAddr>()).await {
            tracing::error!("servidor parou: {e}");
        }
    });
    let mdns = if cfg.announce {
        match announce_mdns(&cfg.name, &id, addr.port()) {
            Ok(d) => Some(d),
            Err(e) => {
                tracing::warn!("mDNS indisponível ({e}); o app ainda conecta pelo QR ou IP");
                None
            }
        }
    } else {
        None
    };
    tracing::info!("servidor Lumen em {addr}");
    Ok(ServerHandle { addr, quiz_addr, _mdns: mdns, task, quiz_tasks, usb_addr, usb_tasks, settings, screens, hub })
}

fn announce_mdns(name: &str, id: &str, port: u16) -> anyhow::Result<mdns_sd::ServiceDaemon> {
    let daemon = mdns_sd::ServiceDaemon::new()?;
    let host = std::env::var("HOSTNAME")
        .or_else(|_| std::fs::read_to_string("/etc/hostname"))
        .map(|h| h.trim().to_string())
        .ok()
        .filter(|h| !h.is_empty())
        .unwrap_or_else(|| "lumen".into());
    let props = [("app", "lumen"), ("v", env!("CARGO_PKG_VERSION")), ("id", id)];
    let info = mdns_sd::ServiceInfo::new(SERVICE_TYPE, name, &format!("{host}.local."), "", port, &props[..])?
        .enable_addr_auto();
    daemon.register(info)?;
    Ok(daemon)
}

async fn info(State(st): State<AppState>) -> impl IntoResponse {
    Json(st.hello())
}

/// A interface. Caminho desconhecido devolve o index.html (as telas usam
/// rotas depois do `#`, então isso só acontece com endereço digitado errado).
async fn asset(State(st): State<AppState>, uri: Uri) -> Response {
    let Some(find) = &st.assets else {
        return (StatusCode::NOT_FOUND, "interface indisponível").into_response();
    };
    let path = uri.path().trim_start_matches('/');
    let path = if path.is_empty() { "index.html" } else { path };
    let found = find(path).or_else(|| if path.contains('.') { None } else { find("index.html") });
    match found {
        Some(a) => {
            // index.html sempre fresco; o resto tem nome com hash (pode guardar).
            let cache = if a.mime.starts_with("text/html") { "no-cache" } else { "public, max-age=31536000, immutable" };
            ([(header::CONTENT_TYPE, a.mime), (header::CACHE_CONTROL, cache.to_string())], a.bytes).into_response()
        }
        None => StatusCode::NOT_FOUND.into_response(),
    }
}

fn release(st: &AppState) -> Option<AndroidRelease> {
    st.android.as_deref().and_then(android_release)
}

async fn app_info(State(st): State<AppState>) -> Response {
    match release(&st) {
        Some(r) => Json(r).into_response(),
        None => fail(StatusCode::NOT_FOUND, "este computador não tem o app Android"),
    }
}

async fn app_apk(State(st): State<AppState>) -> Response {
    let Some(r) = release(&st) else {
        return fail(StatusCode::NOT_FOUND, "este computador não tem o app Android");
    };
    let file = match tokio::fs::File::open(&r.file).await {
        Ok(f) => f,
        Err(e) => return fail(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
    };
    let body = Body::from_stream(tokio_util::io::ReaderStream::new(file));
    let name = format!("attachment; filename=\"Lumen-{}.apk\"", r.version_name);
    (
        [
            (header::CONTENT_TYPE, "application/vnd.android.package-archive".to_string()),
            (header::CONTENT_LENGTH, r.size.to_string()),
            (header::CONTENT_DISPOSITION, name),
            (header::CACHE_CONTROL, "no-cache".to_string()),
        ],
        body,
    )
        .into_response()
}

/// Página simples para instalar o app pela primeira vez (aberta pelo QR).
async fn app_page(State(st): State<AppState>) -> Response {
    let esc = |s: &str| s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    let body = match release(&st) {
        Some(r) => format!(
            r#"<h1>Lumen para Android</h1><p>Versão {v} · {mb:.1} MB</p>
<a class="b" href="/app/lumen.apk">Baixar o app</a>
<ol><li>Toque em <b>Baixar o app</b> e abra o arquivo baixado.</li>
<li>Se o Android pedir, permita instalar apps desta fonte (o navegador).</li>
<li>Abra o Lumen: ele acha <b>{name}</b> sozinho. Digite o PIN de Configurações › Controle remoto.</li></ol>
<p class="m">Depois disso o app se atualiza por aqui mesmo, quando o Lumen do computador tiver versão nova.</p>"#,
            v = esc(&r.version_name),
            mb = r.size as f64 / 1_048_576.0,
            name = esc(&st.name),
        ),
        None => "<h1>Lumen para Android</h1><p>Este computador ainda não tem o app para distribuir.</p>".into(),
    };
    let html = format!(
        r#"<!doctype html><html lang="pt-BR"><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>Lumen para Android</title><style>body{{font-family:system-ui,sans-serif;background:#0b0d12;color:#e8eaf0;max-width:520px;margin:0 auto;padding:28px;line-height:1.5}}
.b{{display:block;text-align:center;background:#7c5cff;color:#fff;text-decoration:none;font-weight:700;padding:16px;border-radius:14px;font-size:18px;margin:20px 0}}
.m{{color:#8a91a8;font-size:14px}}</style>{body}</html>"#
    );
    ([(header::CONTENT_TYPE, "text/html; charset=utf-8")], html).into_response()
}

#[derive(Deserialize)]
struct UploadQuery {
    token: Option<String>,
    /// Nome original do arquivo (a extensão diz o tipo).
    name: String,
    #[serde(default)]
    background: bool,
    /// O celular já sabe a duração e o tamanho (a barra do vídeo funciona
    /// antes de o computador abrir o arquivo).
    #[serde(default)]
    duration_ms: u64,
    #[serde(default)]
    width: u32,
    #[serde(default)]
    height: u32,
}

fn fail(code: StatusCode, msg: impl Into<String>) -> Response {
    let msg = msg.into();
    tracing::debug!(target: "lumen::rede", "pedido recusado ({code}): {msg}");
    (code, Json(serde_json::json!({ "error": msg }))).into_response()
}

/// Quem manda arquivo precisa estar pareado, com envio ligado e função que envia mídia.
/// Devolve a pasta de mídia.
fn may_upload(st: &AppState, token: Option<&str>) -> Result<PathBuf, Response> {
    if !st.authorized(token) {
        return Err(fail(StatusCode::UNAUTHORIZED, NOT_PAIRED));
    }
    let g = st.general();
    if !g.remote.allow_upload {
        return Err(fail(
            StatusCode::FORBIDDEN,
            "O envio de mídia pelo celular está desligado no computador (Configurações › Controle remoto).",
        ));
    }
    let (role, _) = st.who(token, &g);
    if !role.can_send_media() {
        return Err(fail(StatusCode::FORBIDDEN, format!("Sua função ({}) não envia mídia.", role.label())));
    }
    st.media_dir.clone().ok_or_else(|| fail(StatusCode::SERVICE_UNAVAILABLE, "este computador não recebe arquivos"))
}

/// Grava o corpo do pedido em `path`, aos pedaços (vídeo pode ter GBs). Devolve o tamanho.
async fn receive(body: Body, path: &std::path::Path, max: u64) -> Result<u64, (StatusCode, String)> {
    use tokio::io::AsyncWriteExt;
    let io = |e: std::io::Error| (StatusCode::INTERNAL_SERVER_ERROR, format!("não consegui gravar: {e}"));
    let mut f = tokio::fs::File::create(path).await.map_err(io)?;
    let mut stream = body.into_data_stream();
    let mut size = 0u64;
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|e| (StatusCode::BAD_REQUEST, format!("envio interrompido: {e}")))?;
        size += chunk.len() as u64;
        if size > max {
            return Err((StatusCode::PAYLOAD_TOO_LARGE, format!("arquivo grande demais (máximo {} MB)", max / 1024 / 1024)));
        }
        f.write_all(&chunk).await.map_err(io)?;
    }
    f.flush().await.map_err(io)?;
    if size == 0 {
        return Err((StatusCode::BAD_REQUEST, "arquivo vazio".into()));
    }
    Ok(size)
}

/// Recebe uma foto, vídeo ou música do celular.
async fn upload(State(st): State<AppState>, Query(q): Query<UploadQuery>, body: Body) -> Response {
    tracing::debug!(target: "lumen::rede", "recebendo do celular: “{}”", q.name);
    let dir = match may_upload(&st, q.token.as_deref()) {
        Ok(d) => d,
        Err(r) => return r,
    };
    let Some(kind) = MediaKind::from_path(&q.name) else {
        let msg = if lumen_core::present::is_presentation(&q.name) {
            "PowerPoint e PDF vão por Apresentação (atualize o app do celular)"
        } else {
            "formato não suportado (use foto, vídeo ou música)"
        };
        return fail(StatusCode::UNSUPPORTED_MEDIA_TYPE, msg);
    };
    let ext = q.name.rsplit('.').next().unwrap_or("bin").to_lowercase();
    let file = format!("{}.{ext}", uuid::Uuid::new_v4().simple());
    let path = dir.join(&file);
    let result = receive(body, &path, MAX_UPLOAD).await;
    let size = match result {
        Ok(s) => s,
        Err((code, msg)) => {
            let _ = tokio::fs::remove_file(&path).await;
            return fail(code, msg);
        }
    };
    let name = media::display_name(&q.name);
    let added = {
        let db = st.engine.db();
        db.add_media(kind, &name, &file, size, q.background).and_then(|m| {
            if q.duration_ms == 0 && q.width == 0 {
                return Ok(m);
            }
            let info = lumen_core::MediaInfo { width: q.width, height: q.height, duration_ms: q.duration_ms };
            db.set_media_info(m.id, &info)?;
            db.get_media(m.id)
        })
    };
    match added {
        Ok(item) => {
            if let Err(e) = media::mark_from_phone(&st.engine.db(), item.id, now_ms()) {
                tracing::warn!("{e}");
            }
            if let Some(cb) = &st.on_upload {
                cb(&item);
            }
            Json(item).into_response()
        }
        Err(e) => {
            let _ = tokio::fs::remove_file(&path).await;
            fail(StatusCode::INTERNAL_SERVER_ERROR, e.to_string())
        }
    }
}

#[derive(Deserialize)]
struct PresentationQuery {
    token: Option<String>,
    /// Nome original do arquivo (vira o título; a extensão diz o formato).
    name: String,
}

/// Recebe um PowerPoint ou PDF do celular, converte em imagens (fiel ao original) e guarda na
/// mídia. Responde com a apresentação pronta; o celular manda `show_presentation` para projetar.
async fn upload_presentation(State(st): State<AppState>, Query(q): Query<PresentationQuery>, body: Body) -> Response {
    tracing::debug!(target: "lumen::rede", "recebendo apresentação do celular: “{}”", q.name);
    let dir = match may_upload(&st, q.token.as_deref()) {
        Ok(d) => d,
        Err(r) => return r,
    };
    if !lumen_core::present::is_presentation(&q.name) {
        return fail(StatusCode::UNSUPPORTED_MEDIA_TYPE, "formato não suportado (use PowerPoint ou PDF)");
    }
    let ext = q.name.rsplit('.').next().unwrap_or("pdf").to_lowercase();
    let tmp = match tempfile::Builder::new().prefix(".recebendo-").suffix(&format!(".{ext}")).tempfile_in(&dir) {
        Ok(t) => t.into_temp_path(),
        Err(e) => return fail(StatusCode::INTERNAL_SERVER_ERROR, format!("não consegui gravar: {e}")),
    };
    if let Err((code, msg)) = receive(body, &tmp, lumen_core::present::MAX_BYTES).await {
        return fail(code, msg);
    }
    // Converter leva alguns segundos. Termina e guarda mesmo se o celular desistir de esperar.
    let engine = st.engine.clone();
    let name = q.name.clone();
    let done = tokio::task::spawn_blocking(move || {
        let c = lumen_core::present::convert(&tmp, &name, &dir, false)?;
        engine.db().add_presentation(&c.title, &c.slides, c.size, true)
    })
    .await;
    match done {
        Ok(Ok(p)) => {
            if let Some(cb) = &st.on_presentation {
                cb(&p);
            }
            Json(p).into_response()
        }
        Ok(Err(e)) => fail(StatusCode::UNPROCESSABLE_ENTITY, format!("não consegui converter: {e}")),
        Err(e) => fail(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
    }
}

#[derive(Deserialize)]
struct PublishQuery {
    token: Option<String>,
    /// Fixo por celular: reconectar não cria outra câmera.
    id: String,
    #[serde(default)]
    name: String,
}

async fn camera_publish(ws: WebSocketUpgrade, Query(q): Query<PublishQuery>, State(st): State<AppState>) -> Response {
    if !st.authorized(q.token.as_deref()) {
        return fail(StatusCode::UNAUTHORIZED, NOT_PAIRED);
    }
    let (role, _) = st.who(q.token.as_deref(), &st.general());
    if !role.can_send_camera() {
        return fail(StatusCode::FORBIDDEN, format!("Sua função ({}) não envia câmera.", role.label()));
    }
    let id: String = q.id.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').take(64).collect();
    if id.is_empty() {
        return fail(StatusCode::BAD_REQUEST, "id da câmera inválido");
    }
    let name = match q.name.trim() {
        "" => "Celular".to_string(),
        n => n.chars().take(60).collect(),
    };
    ws.max_message_size(MAX_FRAME).on_upgrade(move |socket| publish(socket, st, id, name, q.token))
}

static CONN: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

async fn publish(mut socket: WebSocket, st: AppState, id: String, name: String, token: Option<String>) {
    let conn = CONN.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let (control, mut orders) = tokio::sync::mpsc::unbounded_channel::<phone::PhoneControl>();
    let frames = {
        let Ok(mut m) = st.cameras.lock() else { return };
        // Reaproveita o canal se o celular só reconectou: quem assiste continua.
        let frames = m.remove(&id).and_then(|f| f.tx).unwrap_or_else(|| watch::channel(Bytes::new()).0);
        m.insert(id.clone(), Feed { name, frames: frames.subscribe(), tx: Some(frames.clone()), conn, status: None, control: Some(control) });
        frames
    };
    st.cameras_changed();
    // O app começa em JPEG e passa a H.264 quando o computador diz que abre (o Lumen antigo não diz
    // nada). Não abriu: volta ao JPEG.
    const NO: &str = r#"{"h264":false}"#;
    let mut video: Option<Box<dyn VideoSink>> = None;
    // O app começa em JPEG e passa ao vídeo comprimido quando o computador diz que abre, e por onde.
    let offers = |st: &AppState| {
        let link = st.general().remote.camera_link;
        serde_json::json!({ "h264": true, "srt": link == CameraLink::Srt, "webrtc": link == CameraLink::Webrtc }).to_string()
    };
    let mut offered = offers(&st);
    if st.decoder.is_some() && socket.send(Message::Text(offered.clone().into())).await.is_err() {
        return;
    }
    let mut webrtc: Option<rtc::Link> = None;
    let mut size = (0, 0);
    let mut codec = None;
    let mut settings = st.settings.clone();
    let mut check = tokio::time::interval(std::time::Duration::from_secs(5));
    loop {
        tokio::select! {
            Some(order) = orders.recv() => {
                let text = serde_json::json!({ "control": order }).to_string();
                if socket.send(Message::Text(text.into())).await.is_err() { break; }
            }
            got = async { match &mut webrtc { Some(l) => l.frames.recv().await, None => std::future::pending().await } } => {
                let (Some((c, b)), Some(open)) = (got, &st.decoder) else {
                    webrtc = None;
                    continue;
                };
                let sink = video.get_or_insert_with(|| open(&id, frames.clone()));
                if codec != Some(c) {
                    codec = Some(c);
                    if !sink.start(VideoFormat { width: size.0, height: size.1, rotation: 0, srt: false, codec: c }) {
                        (video, webrtc) = (None, None);
                        continue;
                    }
                }
                sink.push(b);
            }
            msg = socket.recv() => match msg {
                Some(Ok(Message::Binary(b))) if b.starts_with(&[0xFF, 0xD8]) => {
                    (video, webrtc) = (None, None);
                    frames.send_replace(b);
                }
                Some(Ok(Message::Binary(b))) => {
                    let Some(v) = &mut video else { continue };
                    v.push(b);
                    if v.failed() {
                        tracing::warn!("a câmera do celular não abriu em H.264: volta ao JPEG");
                        video = None;
                        if socket.send(Message::Text(NO.into())).await.is_err() { break; }
                    }
                }
                Some(Ok(Message::Text(t))) => {
                    if let Ok(Offer { webrtc: o }) = serde_json::from_str::<Offer>(&t) {
                        let format = VideoFormat { width: o.width, height: o.height, rotation: 0, srt: false, codec: VideoCodec::H264 };
                        (video, webrtc, codec) = (None, None, None);
                        size = (o.width, o.height);
                        let answer = (st.decoder.is_some() && format.valid()).then(|| rtc::accept(&o.offer, o.host)).flatten().map(|(link, answer)| {
                            webrtc = Some(link);
                            answer
                        });
                        let reply = serde_json::json!({ "answer": answer }).to_string();
                        if socket.send(Message::Text(reply.into())).await.is_err() { break; }
                        continue;
                    }
                    if let Ok(phone::Report { status }) = serde_json::from_str(&t) {
                        if let Some(f) = st.cameras.lock().ok().as_mut().and_then(|m| m.get_mut(&id).filter(|f| f.conn == conn)) {
                            f.status = Some(status.trimmed());
                        }
                        continue;
                    }
                    let Some(f) = serde_json::from_str::<VideoFormat>(&t).ok().filter(VideoFormat::valid) else { continue };
                    let Some(open) = &st.decoder else { continue };
                    webrtc = None;
                    let sink = video.get_or_insert_with(|| open(&id, frames.clone()));
                    let answer = if f.srt {
                        // Sem porta: o celular segue por este WebSocket (e manda o formato de novo).
                        Some(serde_json::json!({ "link": sink.listen(f) }).to_string())
                    } else if sink.start(f) {
                        None
                    } else {
                        video = None;
                        Some(NO.to_string())
                    };
                    if let Some(a) = answer {
                        if socket.send(Message::Text(a.into())).await.is_err() { break; }
                    }
                }
                Some(Ok(Message::Close(_))) | None | Some(Err(_)) => break,
                _ => {}
            },
            // Removido no computador, ou a função mudou para uma que não filma: para na hora.
            _ = async { tokio::select! { _ = check.tick() => {}, Ok(()) = settings.changed() => {} } } => {
                if !st.authorized(token.as_deref()) || !st.who(token.as_deref(), &st.general()).0.can_send_camera() {
                    let _ = socket.send(Message::Close(None)).await;
                    break;
                }
                // Mudou a escolha entre SRT e WebRTC: o celular troca na hora.
                let now = offers(&st);
                if st.decoder.is_some() && now != offered {
                    offered = now;
                    if socket.send(Message::Text(offered.clone().into())).await.is_err() { break; }
                }
            }
        }
    }
    drop(video);
    drop(frames);
    let removed = st.cameras.lock().map(|mut m| match m.get(&id) {
        Some(f) if f.conn == conn => m.remove(&id).is_some(),
        _ => false,
    });
    if removed.unwrap_or(false) {
        st.cameras_changed();
    }
}

#[derive(Deserialize)]
struct WatchQuery {
    id: String,
    /// Quadros por segundo no máximo (sem ele, todos).
    fps: Option<u32>,
}

impl WatchQuery {
    fn every(&self) -> Option<std::time::Duration> {
        self.fps.filter(|f| *f > 0).map(|f| std::time::Duration::from_secs_f64(1.0 / f as f64))
    }
}

async fn camera_watch(ws: WebSocketUpgrade, Query(q): Query<WatchQuery>, State(st): State<AppState>) -> Response {
    let rx = st.cameras.lock().ok().and_then(|m| m.get(&q.id).map(|f| f.frames.clone()));
    match rx {
        Some(rx) => ws.on_upgrade(move |socket| watch_camera(socket, rx, q.every())),
        None => fail(StatusCode::NOT_FOUND, "câmera desconectada"),
    }
}

/// A cópia de um telão, só para as janelas deste computador.
async fn screen_watch(
    ws: WebSocketUpgrade,
    ConnectInfo(from): ConnectInfo<SocketAddr>,
    Query(q): Query<WatchQuery>,
    State(st): State<AppState>,
) -> Response {
    if !from.ip().to_canonical().is_loopback() {
        return fail(StatusCode::FORBIDDEN, "só neste computador");
    }
    let rx = st.mirrors.lock().ok().and_then(|m| m.get(&q.id).cloned());
    match rx {
        Some(rx) => ws.on_upgrade(move |socket| watch_camera(socket, rx, q.every())),
        None => fail(StatusCode::NOT_FOUND, "telão fechado"),
    }
}

/// `every`: o menor tempo entre dois quadros.
async fn watch_camera(socket: WebSocket, mut rx: watch::Receiver<Bytes>, every: Option<std::time::Duration>) {
    let (mut tx, mut incoming) = socket.split();
    let mut next = tokio::time::Instant::now();
    let first = rx.borrow_and_update().clone();
    if !first.is_empty() && tx.send(Message::Binary(first)).await.is_err() {
        return;
    }
    loop {
        tokio::select! {
            // O canal fecha quando o celular desconecta de vez.
            changed = async { tokio::time::sleep_until(next).await; rx.changed().await } => {
                if changed.is_err() { break; }
                if let Some(e) = every { next = tokio::time::Instant::now() + e; }
                let frame = rx.borrow_and_update().clone();
                if tx.send(Message::Binary(frame)).await.is_err() { break; }
            }
            msg = incoming.next() => match msg {
                Some(Ok(Message::Close(_))) | None | Some(Err(_)) => break,
                _ => {}
            },
        }
    }
    let _ = tx.send(Message::Close(None)).await;
}

#[derive(Deserialize)]
struct WsQuery {
    screen: Option<String>,
    /// Token de um aparelho já pareado.
    token: Option<String>,
}

async fn ws_handler(
    ws: WebSocketUpgrade,
    ConnectInfo(from): ConnectInfo<SocketAddr>,
    Query(q): Query<WsQuery>,
    State(st): State<AppState>,
) -> impl IntoResponse {
    let screen = q.screen.filter(|s| !s.is_empty() && s.len() <= 64);
    let token = q.token.filter(|t| !t.is_empty() && t.len() <= 128);
    ws.on_upgrade(move |socket| client(socket, st, screen, token, from.ip()))
}

fn encode(msg: &ServerMsg) -> Message {
    Message::Text(serde_json::to_string(msg).unwrap_or_default().into())
}

fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

fn settings_msg(engine: &Engine) -> ServerMsg {
    let db = engine.db();
    ServerMsg::Settings {
        perf: PerfSettings::load(&db).ok().flatten(),
        general: Box::new(GeneralSettings::load(&db).unwrap_or_default()),
        outputs: stage::load_outputs(&db).unwrap_or_default(),
    }
}

/// Conta a tela como conectada enquanto existir.
struct Presence {
    screens: Screens,
    id: Option<String>,
}

impl Presence {
    fn new(screens: Screens, id: Option<String>) -> Self {
        if let (Some(id), Ok(mut m)) = (&id, screens.lock()) {
            *m.entry(id.clone()).or_default() += 1;
        }
        Self { screens, id }
    }
}

impl Drop for Presence {
    fn drop(&mut self) {
        if let (Some(id), Ok(mut m)) = (&self.id, self.screens.lock()) {
            if let Some(n) = m.get_mut(id) {
                *n = n.saturating_sub(1);
                if *n == 0 {
                    m.remove(id);
                }
            }
        }
    }
}

async fn client(socket: WebSocket, st: AppState, screen: Option<String>, mut token: Option<String>, from: IpAddr) {
    tracing::debug!(target: "lumen::rede", "conectou: {}", st.device_label(&token, &screen));
    let mut bye = Bye { screen: screen.clone(), who: st.paired(&token), on_event: st.on_event.clone() };
    bye.hello();
    let _presence = Presence::new(st.screens.clone(), screen.clone());
    let pairing = st.pairing();
    let paired = pairing.valid(token.as_deref());
    if let Some(t) = token.as_deref().filter(|_| paired) {
        let db = st.engine.db();
        let mut p = pairing.clone();
        if p.touch(t, now_ms()) {
            let _ = p.save(&db);
        }
    }
    let (mut tx, mut rx) = socket.split();
    let mut updates = st.engine.subscribe();
    let mut settings = st.settings.clone();
    settings.borrow_and_update();
    let mut notices = st.notices.subscribe();

    let hello = st.hello();
    let first = ServerMsg::State { state: Box::new(updates.borrow_and_update().clone()) };
    let auth = st.auth(&token);
    if tx.send(encode(&hello)).await.is_err()
        || tx.send(encode(&auth)).await.is_err()
        || tx.send(encode(&settings_msg(&st.engine))).await.is_err()
        || tx.send(encode(&first)).await.is_err()
    {
        return;
    }

    // Foto sendo buscada no celular: sem travar a conexão, e o pedido seguinte a cancela.
    let (fetched_tx, mut fetched) = tokio::sync::mpsc::unbounded_channel::<Command>();
    let mut fetching: Option<tokio::task::JoinHandle<()>> = None;

    loop {
        tokio::select! {
            Some(cmd) = fetched.recv() => {
                let mut out = Vec::new();
                st.keep_photo(&cmd);
                st.run(&token, &screen, cmd, &mut out);
                let mut failed = false;
                for msg in &out {
                    if tx.send(encode(msg)).await.is_err() { failed = true; break; }
                }
                if failed { break; }
            }
            changed = updates.changed() => {
                if changed.is_err() { break; }
                let state = updates.borrow_and_update().clone();
                if tx.send(encode(&ServerMsg::State { state: Box::new(state) })).await.is_err() { break; }
            }
            changed = settings.changed() => {
                if changed.is_err() { break; }
                settings.borrow_and_update();
                // A função do aparelho pode ter mudado junto.
                if tx.send(encode(&settings_msg(&st.engine))).await.is_err()
                    || tx.send(encode(&st.auth(&token))).await.is_err() { break; }
            }
            notice = notices.recv() => {
                match notice {
                    Ok((to, text)) if token.as_deref() == Some(to.as_str()) => {
                        if tx.send(encode(&ServerMsg::Notice { text })).await.is_err() { break; }
                    }
                    Err(broadcast::error::RecvError::Closed) => break,
                    _ => {}
                }
            }
            incoming = rx.next() => {
                let Some(Ok(msg)) = incoming else { break };
                let text = match msg {
                    Message::Text(t) => t.to_string(),
                    Message::Close(_) => break,
                    _ => continue,
                };
                // Comandos e consultas só de aparelho pareado. Confere a cada
                // vez: o operador pode remover o aparelho ou mudar a exigência.
                let allowed = |token: &Option<String>| st.pairing().valid(token.as_deref());
                let mut out = Vec::new();
                if let Ok(m) = serde_json::from_str::<ClientMsg>(&text) {
                    match m {
                        ClientMsg::Ping { t } => out.push(ServerMsg::Pong { t, now_ms: now_ms() }),
                        ClientMsg::Pair { pin, name, camera } => match st.pair(&pin, &name, camera) {
                            Ok(t) => {
                                tracing::debug!(target: "lumen::rede", "pareou: “{name}”");
                                token = Some(t.clone());
                                bye.emit(NetEvent::Paired { name: name.clone() });
                                if bye.screen.is_none() && bye.who.is_none() {
                                    bye.who = st.paired(&token);
                                    bye.hello();
                                }
                                out.push(ServerMsg::Paired { token: t });
                                out.push(st.auth(&token));
                            }
                            Err(message) => {
                                tracing::debug!(target: "lumen::rede", "PIN recusado para “{name}”: {message}");
                                bye.emit(NetEvent::PinRefused { name: name.clone() });
                                out.push(ServerMsg::PairFailed { message })
                            }
                        },
                        ClientMsg::Request { id, method, params } => {
                            tracing::trace!(target: "lumen::rede", "{} consulta {method}", st.device_label(&token, &screen));
                            if !allowed(&token) {
                                out.push(ServerMsg::Reply { id, result: None, error: Some(NOT_PAIRED.into()) });
                                out.push(ServerMsg::Auth { required: true, paired: false, role: None });
                            } else if !st.who(token.as_deref(), &st.general()).0.can_ask() {
                                out.push(ServerMsg::Reply { id, result: None, error: Some("Este celular está como Só câmera.".into()) });
                            } else if method == "register_screen" {
                                out.push(match st.register_screen(&token, params) {
                                    Ok(v) => ServerMsg::Reply { id, result: Some(v), error: None },
                                    Err(e) => ServerMsg::Reply { id, result: None, error: Some(e) },
                                });
                            } else {
                                out.push(match request(&st.engine, &method, params) {
                                    Ok(v) => ServerMsg::Reply { id, result: Some(v), error: None },
                                    Err(e) => ServerMsg::Reply { id, result: None, error: Some(e) },
                                });
                            }
                        }
                    }
                } else {
                    match serde_json::from_str::<Command>(&text) {
                        Ok(_) if !allowed(&token) => {
                            out.push(ServerMsg::Error { message: NOT_PAIRED.into() });
                            out.push(ServerMsg::Auth { required: true, paired: false, role: None });
                        }
                        Ok(cmd) => {
                            if matches!(cmd, Command::SetMediaLayer { .. } | Command::ShowRemote { .. } | Command::ClearMedia | Command::ClearLive) {
                                if let Some(old) = fetching.take() {
                                    old.abort();
                                }
                            }
                            match cmd {
                                Command::ShowRemote { kind: MediaKind::Image, source, name, .. } => {
                                    let (dir, done) = (st.media_dir.clone(), fetched_tx.clone());
                                    fetching = Some(tokio::spawn(async move {
                                        let _ = done.send(fetch_photo(dir, from, source, name).await);
                                    }));
                                }
                                cmd => {
                                    let cmd = own_video(cmd, from);
                                    // Antes de aplicar: o player já abre pelo endereço certo.
                                    let copy = st.prepare_copy(&cmd);
                                    st.run(&token, &screen, cmd, &mut out);
                                    if let Some(copy) = copy {
                                        if !out.iter().any(|m| matches!(m, ServerMsg::Error { .. })) {
                                            st.start_copy(copy);
                                        }
                                    }
                                }
                            }
                        }
                        Err(e) => {
                            tracing::debug!(target: "lumen::rede", "comando inválido de {}: {e} · {}", st.device_label(&token, &screen), lumen_core::engine::clip(&text, 300));
                            out.push(ServerMsg::Error { message: format!("comando inválido: {e}") })
                        }
                    }
                }
                let mut failed = false;
                for msg in &out {
                    if tx.send(encode(msg)).await.is_err() { failed = true; break; }
                }
                if failed { break; }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// O servidor atende em `0.0.0.0`; o Windows não deixa conectar nesse endereço.
    fn here(server: &ServerHandle) -> SocketAddr {
        (std::net::Ipv4Addr::LOCALHOST, server.addr.port()).into()
    }
    use lumen_core::{Db, Song};
    use tokio_tungstenite::{connect_async, tungstenite::Message as TMsg};

    async fn next_msg(
        ws: &mut (impl StreamExt<Item = Result<TMsg, tokio_tungstenite::tungstenite::Error>> + Unpin),
    ) -> ServerMsg {
        loop {
            if let TMsg::Text(t) = ws.next().await.unwrap().unwrap() {
                return serde_json::from_str(t.as_str()).unwrap();
            }
        }
    }

    #[tokio::test]
    async fn client_gets_state_and_can_send_commands() {
        let db = Db::open_in_memory().unwrap();
        let id = db.save_song(&Song { title: "T".into(), lyrics: "a\n\nb".into(), ..Default::default() }).unwrap();
        let engine = Engine::new(db);
        let server = start(engine.clone(), Config::new("Teste", 0)).await.unwrap();

        let (mut ws, _) = connect_async(format!("ws://{}/ws?screen=tv1", here(&server))).await.unwrap();
        assert!(matches!(next_msg(&mut ws).await, ServerMsg::Hello { .. }));
        assert!(matches!(next_msg(&mut ws).await, ServerMsg::Auth { required: true, paired: false, .. }));
        assert!(matches!(next_msg(&mut ws).await, ServerMsg::Settings { .. }));
        assert!(matches!(next_msg(&mut ws).await, ServerMsg::State { .. }));
        assert_eq!(server.connected().get("tv1"), Some(&1));

        ws.send(TMsg::Text(r#"{"type":"ping","t":12.5}"#.into())).await.unwrap();
        let ServerMsg::Pong { t, now_ms } = next_msg(&mut ws).await else { panic!() };
        assert!(t == 12.5 && now_ms > 0);

        // Sem parear: assiste, mas não manda nem consulta.
        ws.send(TMsg::Text(r#"{"type":"next"}"#.into())).await.unwrap();
        assert!(matches!(next_msg(&mut ws).await, ServerMsg::Error { .. }));
        assert!(matches!(next_msg(&mut ws).await, ServerMsg::Auth { paired: false, .. }));
        let pin = Pairing::load(&engine.db()).unwrap().pin;
        let wrong = if pin == "0000" { "1111" } else { "0000" };
        ws.send(TMsg::Text(format!(r#"{{"type":"pair","pin":"{wrong}"}}"#).into())).await.unwrap();
        assert!(matches!(next_msg(&mut ws).await, ServerMsg::PairFailed { .. }));
        ws.send(TMsg::Text(format!(r#"{{"type":"pair","pin":"{pin}","name":"Teste"}}"#).into())).await.unwrap();
        let ServerMsg::Paired { token } = next_msg(&mut ws).await else { panic!() };
        assert!(matches!(next_msg(&mut ws).await, ServerMsg::Auth { paired: true, .. }));

        ws.send(TMsg::Text(r#"{"type":"request","id":7,"method":"search_songs","params":{"query":"T"}}"#.into()))
            .await
            .unwrap();
        let ServerMsg::Reply { id: 7, result: Some(songs), error: None } = next_msg(&mut ws).await else { panic!() };
        assert_eq!(songs[0]["title"], "T");
        ws.send(TMsg::Text(r#"{"type":"request","id":8,"method":"nada"}"#.into())).await.unwrap();
        assert!(matches!(next_msg(&mut ws).await, ServerMsg::Reply { id: 8, error: Some(_), .. }));

        server.settings_changed();
        assert!(matches!(next_msg(&mut ws).await, ServerMsg::Settings { .. }));
        assert!(matches!(next_msg(&mut ws).await, ServerMsg::Auth { paired: true, role: Some(Role::Operator), .. }));

        let cmd = serde_json::json!({"type": "add_song", "song_id": id}).to_string();
        ws.send(TMsg::Text(cmd.into())).await.unwrap();
        let ServerMsg::State { state } = next_msg(&mut ws).await else { panic!() };
        assert_eq!(state.service.items.len(), 1);

        ws.send(TMsg::Text(r#"{"type":"go_live","item":"00000000-0000-0000-0000-000000000000","slide":0}"#.into()))
            .await
            .unwrap();
        assert!(matches!(next_msg(&mut ws).await, ServerMsg::Error { .. }));

        drop(ws);
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
        assert!(server.connected().is_empty(), "tela desconectada sai da lista");

        // Próxima conexão com o token: já entra pareado.
        let (mut ws2, _) = connect_async(format!("ws://{}/ws?token={token}", here(&server))).await.unwrap();
        assert!(matches!(next_msg(&mut ws2).await, ServerMsg::Hello { .. }));
        assert!(matches!(next_msg(&mut ws2).await, ServerMsg::Auth { paired: true, .. }));

        // Aparelho removido no computador: perde o controle na hora.
        {
            let db = engine.db();
            let mut p = Pairing::load(&db).unwrap();
            p.remove(&token);
            p.save(&db).unwrap();
        }
        next_msg(&mut ws2).await; // settings
        next_msg(&mut ws2).await; // state
        ws2.send(TMsg::Text(r#"{"type":"next"}"#.into())).await.unwrap();
        assert!(matches!(next_msg(&mut ws2).await, ServerMsg::Error { .. }));
    }

    /// O IP muda de uma rede para outra; a identificação não (nem ao reiniciar o servidor).
    #[tokio::test]
    async fn server_id_stays_the_same() {
        let engine = Engine::new(Db::open_in_memory().unwrap());
        let mut ids = vec![];
        for name in ["Casa", "Igreja"] {
            let server = start(engine.clone(), Config::new(name, 0)).await.unwrap();
            let (mut ws, _) = connect_async(format!("ws://{}/ws", here(&server))).await.unwrap();
            let ServerMsg::Hello { name: n, id, .. } = next_msg(&mut ws).await else { panic!() };
            assert_eq!(n, name);
            ids.push(id);
        }
        assert_eq!(ids[0].len(), 32);
        assert_eq!(ids[0], ids[1]);
        // Outro computador, outra identificação.
        assert_ne!(ids[0], lumen_core::pairing::server_id(&Db::open_in_memory().unwrap()).unwrap());
    }

    #[tokio::test]
    async fn network_events_for_the_notification_center() {
        let engine = Engine::new(Db::open_in_memory().unwrap());
        let seen: Arc<Mutex<Vec<NetEvent>>> = Arc::default();
        let s = seen.clone();
        let cfg = Config { on_event: Some(Arc::new(move |e| s.lock().unwrap().push(e))), ..Config::new("T", 0) };
        let server = start(engine.clone(), cfg).await.unwrap();
        let settle = || tokio::time::sleep(std::time::Duration::from_millis(200));

        // Sem parear não é ninguém: nada a avisar.
        let (mut ws, _) = connect_async(format!("ws://{}/ws", here(&server))).await.unwrap();
        for _ in 0..4 {
            next_msg(&mut ws).await;
        }
        assert!(seen.lock().unwrap().is_empty());
        let pin = Pairing::load(&engine.db()).unwrap().pin;
        let wrong = if pin == "0000" { "1111" } else { "0000" };
        ws.send(TMsg::Text(format!(r#"{{"type":"pair","pin":"{wrong}","name":"Galaxy"}}"#).into())).await.unwrap();
        next_msg(&mut ws).await;
        ws.send(TMsg::Text(format!(r#"{{"type":"pair","pin":"{pin}","name":"Galaxy"}}"#).into())).await.unwrap();
        let ServerMsg::Paired { token } = next_msg(&mut ws).await else { panic!() };
        drop(ws);
        settle().await;
        let galaxy = || ("Galaxy".to_string(), "Operador".to_string());
        assert_eq!(
            *seen.lock().unwrap(),
            vec![
                NetEvent::PinRefused { name: "Galaxy".into() },
                NetEvent::Paired { name: "Galaxy".into() },
                NetEvent::DeviceIn { name: galaxy().0, role: galaxy().1 },
                NetEvent::DeviceOut { name: galaxy().0, role: galaxy().1 },
            ]
        );
        seen.lock().unwrap().clear();

        // Voltando com o token, e uma tela pela rede.
        let (ws, _) = connect_async(format!("ws://{}/ws?token={token}", here(&server))).await.unwrap();
        let (tv, _) = connect_async(format!("ws://{}/ws?screen=tv1", here(&server))).await.unwrap();
        settle().await;
        drop(tv);
        settle().await;
        drop(ws);
        settle().await;
        assert_eq!(
            *seen.lock().unwrap(),
            vec![
                NetEvent::DeviceIn { name: galaxy().0, role: galaxy().1 },
                NetEvent::ScreenIn { id: "tv1".into() },
                NetEvent::ScreenOut { id: "tv1".into() },
                NetEvent::DeviceOut { name: galaxy().0, role: galaxy().1 },
            ]
        );
    }

    #[tokio::test]
    async fn phone_in_screen_mode_shows_up_in_the_screens_list() {
        let engine = Engine::new(Db::open_in_memory().unwrap());
        let calls = Arc::new(Mutex::new(0));
        let c = calls.clone();
        let cfg = Config { on_outputs: Some(Arc::new(move |_| *c.lock().unwrap() += 1)), ..Config::new("T", 0) };
        let server = start(engine.clone(), cfg).await.unwrap();
        let (mut ws, _) = connect_async(format!("ws://{}/ws", here(&server))).await.unwrap();
        for _ in 0..4 {
            next_msg(&mut ws).await; // hello, auth, settings, state
        }
        let pin = Pairing::load(&engine.db()).unwrap().pin;
        ws.send(TMsg::Text(format!(r#"{{"type":"pair","pin":"{pin}","name":"Galaxy A54"}}"#).into())).await.unwrap();
        next_msg(&mut ws).await; // paired
        next_msg(&mut ws).await; // auth
        let ask = |id: u64, screen: &str, role: &str| {
            let params = serde_json::json!({"id": screen, "role": role, "name": "SM-A546E"});
            TMsg::Text(serde_json::json!({"type": "request", "id": id, "method": "register_screen", "params": params}).to_string().into())
        };

        ws.send(ask(1, "cel-ab12cd34", "preacher")).await.unwrap();
        let ServerMsg::Reply { id: 1, result: Some(o), error: None } = next_msg(&mut ws).await else { panic!() };
        assert_eq!((o["id"].as_str(), o["name"].as_str(), o["role"].as_str()), (Some("cel-ab12cd34"), Some("Galaxy A54"), Some("preacher")));
        assert_eq!(o["network"], true);
        // As outras telas recebem a lista nova.
        let ServerMsg::Settings { outputs, .. } = next_msg(&mut ws).await else { panic!() };
        assert!(outputs.iter().any(|o| o.id == "cel-ab12cd34"));
        next_msg(&mut ws).await; // auth
        assert_eq!(*calls.lock().unwrap(), 1, "o computador fica sabendo");

        // Trocou a função no celular: a mesma tela, com o nome que o operador deu.
        {
            let db = engine.db();
            let mut list = stage::load_outputs(&db).unwrap();
            list.iter_mut().find(|o| o.id == "cel-ab12cd34").unwrap().name = "Púlpito".into();
            stage::save_outputs(&db, &list).unwrap();
        }
        ws.send(ask(2, "cel-ab12cd34", "presentation")).await.unwrap();
        let ServerMsg::Reply { id: 2, result: Some(o), .. } = next_msg(&mut ws).await else { panic!() };
        assert_eq!((o["name"].as_str(), o["role"].as_str()), (Some("Púlpito"), Some("presentation")));
        let list = stage::load_outputs(&engine.db()).unwrap();
        assert_eq!(list.len(), 2, "uma tela por celular");
        next_msg(&mut ws).await; // settings
        next_msg(&mut ws).await; // auth

        // Mesma função de novo: nada muda.
        ws.send(ask(3, "cel-ab12cd34", "presentation")).await.unwrap();
        assert!(matches!(next_msg(&mut ws).await, ServerMsg::Reply { id: 3, result: Some(_), .. }));
        assert_eq!(*calls.lock().unwrap(), 2);

        // Telas do computador ficam fora do alcance do celular.
        ws.send(ask(4, "main", "preacher")).await.unwrap();
        assert!(matches!(next_msg(&mut ws).await, ServerMsg::Reply { id: 4, error: Some(_), .. }));
        assert_eq!(stage::load_outputs(&engine.db()).unwrap()[0].role, lumen_core::OutputRole::Presentation);
    }

    #[tokio::test]
    async fn too_many_wrong_pins_block_for_a_minute() {
        let engine = Engine::new(Db::open_in_memory().unwrap());
        let server = start(engine.clone(), Config::new("T", 0)).await.unwrap();
        let pin = Pairing::load(&engine.db()).unwrap().pin;
        let wrong = if pin == "0000" { "1111" } else { "0000" };
        let (mut ws, _) = connect_async(format!("ws://{}/ws", here(&server))).await.unwrap();
        for _ in 0..3 {
            next_msg(&mut ws).await; // hello, auth, settings…
        }
        next_msg(&mut ws).await; // state
        for _ in 0..MAX_FAILS {
            ws.send(TMsg::Text(format!(r#"{{"type":"pair","pin":"{wrong}"}}"#).into())).await.unwrap();
            assert!(matches!(next_msg(&mut ws).await, ServerMsg::PairFailed { .. }));
        }
        // Até o código certo é recusado durante o bloqueio.
        ws.send(TMsg::Text(format!(r#"{{"type":"pair","pin":"{pin}"}}"#).into())).await.unwrap();
        let ServerMsg::PairFailed { message } = next_msg(&mut ws).await else { panic!() };
        assert!(message.contains("Espere"));
    }

    #[tokio::test]
    async fn serves_interface_and_media() {
        let dir = std::env::temp_dir().join(format!("lumen-srv-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("a.txt"), b"0123456789").unwrap();
        let assets: AssetFn = Arc::new(|p: &str| {
            (p == "index.html").then(|| Asset { bytes: b"<html>ok</html>".to_vec(), mime: "text/html".into() })
        });
        let cfg = Config { media_dir: Some(dir.clone()), assets: Some(assets), ..Config::new("T", 0) };
        let server = start(Engine::new(Db::open_in_memory().unwrap()), cfg).await.unwrap();

        let get = |path: &str, range: Option<&str>| {
            let addr = here(&server);
            let path = path.to_string();
            let range = range.map(str::to_string);
            async move {
                use tokio::io::{AsyncReadExt, AsyncWriteExt};
                let mut s = tokio::net::TcpStream::connect(addr).await.unwrap();
                let extra = range.map(|r| format!("Range: {r}\r\n")).unwrap_or_default();
                s.write_all(format!("GET {path} HTTP/1.1\r\nHost: x\r\n{extra}Connection: close\r\n\r\n").as_bytes()).await.unwrap();
                let mut out = String::new();
                s.read_to_string(&mut out).await.unwrap();
                out
            }
        };
        assert!(get("/", None).await.ends_with("<html>ok</html>"));
        assert!(get("/tela", None).await.ends_with("<html>ok</html>"), "rota da interface cai no index");
        let phone = lumen_core::remote::register("192.168.0.7".parse().unwrap(), ":40123/v/abc").unwrap();
        let there = get(&format!("/media/{}", phone.replace(':', "%3A")), None).await;
        assert!(there.starts_with("HTTP/1.1 307") && there.contains("location: http://192.168.0.7:40123/v/abc"), "{there}");
        assert!(get("/media/nada.mp4", None).await.starts_with("HTTP/1.1 404"));
        let part = get("/media/a.txt", Some("bytes=2-4")).await;
        assert!(part.starts_with("HTTP/1.1 206") && part.ends_with("234"), "vídeo precisa de Range: {part}");
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Pareia direto no banco (como se o celular tivesse digitado o código).
    fn paired_token(engine: &Engine) -> String {
        let db = engine.db();
        let mut p = Pairing::load(&db).unwrap();
        let pin = p.pin.clone();
        let t = p.pair(&pin, "Cel", 1).unwrap();
        p.save(&db).unwrap();
        t
    }

    async fn http(addr: SocketAddr, head: &str, body: &[u8]) -> String {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let mut s = tokio::net::TcpStream::connect(addr).await.unwrap();
        s.write_all(format!("{head}\r\nHost: x\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len()).as_bytes())
            .await
            .unwrap();
        s.write_all(body).await.unwrap();
        let mut out = String::new();
        s.read_to_string(&mut out).await.unwrap();
        out
    }

    #[tokio::test]
    async fn quiz_page_and_votes_from_the_browser() {
        use lumen_core::interactive::{Question, QuizDef};
        let engine = Engine::new(Db::open_in_memory().unwrap());
        let server = start(engine.clone(), Config::new("T", 0)).await.unwrap();
        let page = http(here(&server), "GET /quiz HTTP/1.1", b"").await;
        assert!(page.starts_with("HTTP/1.1 200") && page.contains("Quiz da igreja"));
        let quiz = QuizDef {
            title: "Heróis".into(),
            seconds: 30,
            auto: false,
            reveal_after: 3,
            next_after: 8,
            questions: vec![Question { text: "Cova dos leões?".into(), options: vec!["José".into(), "Daniel".into()], correct: 1 }],
        };
        engine.apply(Command::QuizLoad { quiz }).unwrap();
        // Sala de espera: quem abre a página com o nome conta como conectado.
        let lobby = http(here(&server), "GET /quiz/state?voter=v1&name=Ana HTTP/1.1", b"").await;
        assert!(lobby.contains("\"lobby\":true") && lobby.contains("\"online\":1"), "{lobby}");
        engine.apply(Command::QuizGoto { index: 0 }).unwrap();
        let st = http(here(&server), "GET /quiz/state HTTP/1.1", b"").await;
        assert!(st.contains("Cova dos le") && st.contains("\"correct\":null"), "{st}");
        assert!(st.contains("\"answered\":0"), "{st}");
        let body = br#"{"voter":"v1","name":"Ana","option":1}"#;
        let ok = http(here(&server), "POST /quiz/vote HTTP/1.1\r\nContent-Type: application/json", body).await;
        assert!(ok.starts_with("HTTP/1.1 204"), "{ok}");
        engine.apply(Command::QuizReveal).unwrap();
        let late = http(here(&server), "POST /quiz/vote HTTP/1.1\r\nContent-Type: application/json", body).await;
        assert!(late.starts_with("HTTP/1.1 409"), "{late}");
        let q = engine.snapshot().interactive.quiz.unwrap();
        assert_eq!(q.ranking()[0].0, "Ana");
        assert_eq!(q.answered(), (1, 1));

        // A porta pública só tem o quiz: nada de WebSocket, mídia ou app.
        let page = http(server.quiz_addr, "GET /quiz HTTP/1.1", b"").await;
        assert!(page.starts_with("HTTP/1.1 200"), "{page}");
        for path in ["/ws", "/app/lumen.apk", "/media/x.jpg", "/quiz/qr.svg", "/upload", "/info"] {
            let no = http(server.quiz_addr, &format!("GET {path} HTTP/1.1"), b"").await;
            assert!(no.starts_with("HTTP/1.1 404") || no.starts_with("HTTP/1.1 405"), "{path}: {no}");
        }
        let root = http(server.quiz_addr, "GET / HTTP/1.1", b"").await;
        assert!(root.starts_with("HTTP/1.1 303") && root.contains("/quiz"), "{root}");
        // Fechou a página: sai na hora; o QR segue o endereço público.
        let bye = http(server.quiz_addr, "POST /quiz/leave HTTP/1.1\r\nContent-Type: text/plain", br#"{"voter":"v1"}"#).await;
        assert!(bye.starts_with("HTTP/1.1 204"), "{bye}");
        assert!(engine.snapshot().interactive.quiz.unwrap().online.is_empty());
        // Link público sendo criado: as telas não mostram o QR da rede.
        server.set_quiz_preparing(true);
        let link = http(here(&server), "GET /quiz/link HTTP/1.1", b"").await;
        assert!(link.contains(r#""preparing":true"#) && link.contains(r#""url":null"#), "{link}");
        server.set_quiz_public_url(Some("https://abc.trycloudflare.com/quiz".into()));
        let link = http(here(&server), "GET /quiz/link HTTP/1.1", b"").await;
        assert!(link.contains("https://abc.trycloudflare.com/quiz"), "{link}");
    }

    #[tokio::test]
    async fn phone_uploads_media_only_when_paired() {
        let dir = tempfile::tempdir().unwrap();
        let engine = Engine::new(Db::open_in_memory().unwrap());
        let got = Arc::new(Mutex::new(Vec::<i64>::new()));
        let g = got.clone();
        let cfg = Config {
            media_dir: Some(dir.path().into()),
            on_upload: Some(Arc::new(move |m: &MediaItem| g.lock().unwrap().push(m.id))),
            ..Config::new("T", 0)
        };
        let server = start(engine.clone(), cfg).await.unwrap();
        let no = http(here(&server), "POST /upload?name=foto.jpg HTTP/1.1", b"jpg").await;
        assert!(no.starts_with("HTTP/1.1 401"), "{no}");

        let token = paired_token(&engine);
        let bad = http(here(&server), &format!("POST /upload?token={token}&name=x.exe HTTP/1.1"), b"x").await;
        assert!(bad.starts_with("HTTP/1.1 415"), "{bad}");
        let ok = http(here(&server), &format!("POST /upload?token={token}&name=Culto%20domingo.MP4&duration_ms=42000 HTTP/1.1"), b"0123456789").await;
        assert!(ok.starts_with("HTTP/1.1 200"), "{ok}");
        let items = engine.db().list_media(Default::default(), "").unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!((items[0].name.as_str(), items[0].kind, items[0].size_bytes), ("Culto domingo", MediaKind::Video, 10));
        assert_eq!(std::fs::read(dir.path().join(&items[0].file)).unwrap(), b"0123456789");
        assert_eq!(*got.lock().unwrap(), vec![items[0].id]);
        assert_eq!(items[0].duration_ms, 42_000, "duração informada pelo celular");

        // O celular pergunta o que já está no computador para não mandar de novo.
        let files = serde_json::json!({ "files": [
            { "name": "Culto domingo.MP4", "size": 10 },
            { "name": "Culto domingo.MP4", "size": 11 },
            { "name": "nota.txt", "size": 10 },
        ]});
        let known = request(&engine, "known_media", files).unwrap();
        assert_eq!(known[0]["id"], items[0].id);
        assert!(known[1].is_null() && known[2].is_null(), "{known}");
    }

    #[tokio::test]
    async fn fetches_the_photo_the_phone_projects() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let phone = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = phone.local_addr().unwrap().port();
        tokio::spawn(async move {
            let (mut s, _) = phone.accept().await.unwrap();
            let _ = s.read(&mut [0; 512]).await;
            s.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 4\r\nConnection: close\r\n\r\nfoto").await.unwrap();
        });
        let dir = tempfile::tempdir().unwrap();
        let ip = "127.0.0.1".parse().unwrap();
        let cmd = fetch_photo(Some(dir.path().into()), ip, format!(":{port}/v/abc/png"), "Batismo".into()).await;
        let Command::ShowRemote { source, .. } = &cmd else { panic!() };
        assert!(source.ends_with(".png") && lumen_core::remote::is_temp(source), "{source}");
        assert_eq!(std::fs::read(dir.path().join(source)).unwrap(), b"foto");
        Engine::new(Db::open_in_memory().unwrap()).apply(cmd).unwrap();
        // Celular fora da rede: o motor recusa, e o app copia o arquivo.
        let gone = fetch_photo(Some(dir.path().into()), ip, ":1999/v/abc/png".into(), "x".into()).await;
        assert!(Engine::new(Db::open_in_memory().unwrap()).apply(gone).is_err());
    }

    #[tokio::test]
    async fn phone_sends_presentations() {
        let dir = tempfile::tempdir().unwrap();
        let engine = Engine::new(Db::open_in_memory().unwrap());
        let got = Arc::new(Mutex::new(0));
        let g = got.clone();
        let cfg = Config {
            media_dir: Some(dir.path().into()),
            on_presentation: Some(Arc::new(move |_| *g.lock().unwrap() += 1)),
            ..Config::new("T", 0)
        };
        let server = start(engine.clone(), cfg).await.unwrap();
        let no = http(here(&server), "POST /upload/presentation?name=a.pdf HTTP/1.1", b"pdf").await;
        assert!(no.starts_with("HTTP/1.1 401"), "{no}");
        let token = paired_token(&engine);
        let bad = http(here(&server), &format!("POST /upload/presentation?token={token}&name=foto.jpg HTTP/1.1"), b"x").await;
        assert!(bad.starts_with("HTTP/1.1 415"), "{bad}");
        // PowerPoint ou PDF pelo envio de fotos: avisa que é pelo outro caminho.
        let old = http(here(&server), &format!("POST /upload?token={token}&name=a.pdf HTTP/1.1"), b"x").await;
        assert!(old.starts_with("HTTP/1.1 415") && old.contains("Apresenta"), "{old}");
        // Arquivo quebrado: não guarda nada e não deixa sobra na pasta.
        let broken = http(here(&server), &format!("POST /upload/presentation?token={token}&name=a.pdf HTTP/1.1"), b"nada").await;
        assert!(broken.starts_with("HTTP/1.1 422"), "{broken}");
        assert!(std::fs::read_dir(dir.path()).unwrap().all(|e| !e.unwrap().file_name().to_string_lossy().starts_with(".recebendo")));
        assert!(engine.db().list_presentations("").unwrap().is_empty());

        // PDF de verdade (precisa do pdftoppm, que vem no poppler-utils).
        if std::process::Command::new(lumen_core::tools::program("pdftoppm")).arg("-v").output().is_err() {
            return;
        }
        let pdf = b"%PDF-1.4\n1 0 obj<</Type/Catalog/Pages 2 0 R>>endobj\n2 0 obj<</Type/Pages/Kids[3 0 R]/Count 1>>endobj\n\
3 0 obj<</Type/Page/Parent 2 0 R/MediaBox[0 0 320 180]>>endobj\ntrailer<</Root 1 0 R>>\n%%EOF\n";
        let ok = http(here(&server), &format!("POST /upload/presentation?token={token}&name=Prega%C3%A7%C3%A3o.pdf HTTP/1.1"), pdf).await;
        assert!(ok.starts_with("HTTP/1.1 200"), "{ok}");
        let list = engine.db().list_presentations("").unwrap();
        assert_eq!((list[0].title.as_str(), list[0].slides.len(), list[0].from_phone), ("Pregação", 1, true));
        assert!(dir.path().join(list[0].slides[0].image.as_deref().unwrap()).exists());
        assert_eq!(*got.lock().unwrap(), 1);
        // O celular vê a lista em Do computador › Apresentações.
        assert_eq!(request(&engine, "list_presentations", serde_json::json!({})).unwrap()[0]["id"], list[0].id);
    }

    #[tokio::test]
    async fn phone_camera_streams_frames_to_screens() {
        let engine = Engine::new(Db::open_in_memory().unwrap());
        let server = start(engine.clone(), Config::new("T", 0)).await.unwrap();
        let url = |q: &str| format!("ws://{}/camera/{q}", here(&server));
        assert!(connect_async(url("publish?id=cel1&name=Galaxy")).await.is_err(), "sem parear não transmite");

        let token = paired_token(&engine);
        let (mut cam, _) = connect_async(url(&format!("publish?token={token}&id=cel1&name=Galaxy"))).await.unwrap();
        let mut state = engine.subscribe();
        while state.borrow_and_update().cameras.is_empty() {
            state.changed().await.unwrap();
        }
        assert_eq!(engine.snapshot().cameras[0].name, "Galaxy");
        engine.apply(Command::ShowCamera { id: "cel1".into() }).unwrap();

        let (mut tv, _) = connect_async(url("watch?id=cel1")).await.unwrap();
        cam.send(TMsg::Binary(vec![0xFF, 0xD8, 1, 2].into())).await.unwrap();
        loop {
            if let TMsg::Binary(b) = tv.next().await.unwrap().unwrap() {
                if !b.is_empty() {
                    assert_eq!(&b[..], &[0xFF, 0xD8, 1, 2]);
                    break;
                }
            }
        }

        cam.close(None).await.unwrap();
        while !state.borrow_and_update().cameras.is_empty() {
            state.changed().await.unwrap();
        }
        assert!(engine.snapshot().live_camera.is_none(), "celular saiu: a câmera sai do ar");
        assert!(connect_async(url("watch?id=cel1")).await.is_err());
    }

    #[tokio::test]
    async fn serves_android_app_with_version() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("app-debug.apk"), b"APK!").unwrap();
        std::fs::write(
            dir.path().join("output-metadata.json"),
            r#"{"applicationId":"app.lumen.remote","elements":[{"versionCode":42,"versionName":"0.2.0","outputFile":"app-debug.apk"}]}"#,
        )
        .unwrap();
        let r = android_release(dir.path()).unwrap();
        assert_eq!((r.version_code, r.version_name.as_str(), r.size), (42, "0.2.0", 4));

        let cfg = Config { android: Some(dir.path().into()), ..Config::new("T", 0) };
        let server = start(Engine::new(Db::open_in_memory().unwrap()), cfg).await.unwrap();
        let info = http(here(&server), "GET /app/android.json HTTP/1.1", b"").await;
        assert!(info.contains(r#""version_code":42"#), "{info}");
        let apk = http(here(&server), "GET /app/lumen.apk HTTP/1.1", b"").await;
        assert!(apk.starts_with("HTTP/1.1 200") && apk.ends_with("APK!"), "{apk}");
        assert!(apk.contains("application/vnd.android.package-archive"));
        assert!(http(here(&server), "GET /app HTTP/1.1", b"").await.contains("Versão 0.2.0"));

        let none = start(Engine::new(Db::open_in_memory().unwrap()), Config::new("T", 0)).await.unwrap();
        assert!(http(here(&none), "GET /app/android.json HTTP/1.1", b"").await.starts_with("HTTP/1.1 404"));
    }

    #[tokio::test]
    async fn computer_camera_joins_the_hub() {
        let engine = Engine::new(Db::open_in_memory().unwrap());
        let server = start(engine.clone(), Config::new("T", 0)).await.unwrap();
        let (tx, rx) = watch::channel(Bytes::new());
        server.add_camera("pc-video0", "Webcam", rx);
        assert_eq!(engine.snapshot().cameras[0].name, "Webcam");
        let (mut tv, _) = connect_async(format!("ws://{}/camera/watch?id=pc-video0", here(&server))).await.unwrap();
        tx.send_replace(Bytes::from_static(b"jpg"));
        loop {
            if let TMsg::Binary(b) = tv.next().await.unwrap().unwrap() {
                assert_eq!(&b[..], b"jpg");
                break;
            }
        }
        server.remove_camera("pc-video0");
        assert!(engine.snapshot().cameras.is_empty());
        server.add_camera("pc-video0", "Webcam", tx.subscribe());
        drop(server);
        assert!(engine.snapshot().cameras.is_empty(), "servidor desligado: câmeras somem");
    }

    #[tokio::test]
    async fn previews_get_fewer_frames_and_the_screen_copy() {
        let server = start(Engine::new(Db::open_in_memory().unwrap()), Config::new("T", 0)).await.unwrap();
        let (tx, rx) = watch::channel(Bytes::new());
        server.add_camera("cam", "Webcam", rx);
        let (mut slow, _) = connect_async(format!("ws://{}/camera/watch?id=cam&fps=10", here(&server))).await.unwrap();
        // 1 s de câmera a uns 100 quadros por segundo; a prévia recebe perto de 10.
        let feeder = tokio::spawn(async move {
            // Pelo relógio, não pela conta: no Windows cada espera de 10 ms leva uns 16.
            let start = std::time::Instant::now();
            while start.elapsed() < std::time::Duration::from_secs(1) {
                tx.send_replace(Bytes::from_static(b"quadro"));
                tokio::time::sleep(std::time::Duration::from_millis(10)).await;
            }
            tx.send_replace(Bytes::from_static(b"ultimo"));
            tokio::time::sleep(std::time::Duration::from_millis(400)).await;
        });
        let mut got = vec![];
        while let Ok(Some(Ok(m))) = tokio::time::timeout(std::time::Duration::from_millis(300), slow.next()).await {
            if let TMsg::Binary(b) = m {
                got.push(b.to_vec());
            }
        }
        feeder.await.unwrap();
        assert!((6..=14).contains(&got.len()), "{} quadros", got.len());
        assert_eq!(got.last().unwrap(), b"ultimo", "o último quadro sempre chega");

        let url = format!("ws://{}/screen/watch?id=main", here(&server));
        assert!(connect_async(url.clone()).await.is_err(), "telão fechado");
        let (_keep, rx) = watch::channel(Bytes::from_static(b"copia"));
        server.set_mirror("main", Some(rx));
        let (mut ws, _) = connect_async(url.clone()).await.unwrap();
        assert_eq!(&ws.next().await.unwrap().unwrap().into_data()[..], b"copia");
        server.set_mirror("main", None);
        assert!(connect_async(url).await.is_err());
    }

    /// Celular emprestado: entra como "Só câmera", manda a imagem e mais nada; a função trocada no
    /// computador vale na hora.
    #[tokio::test]
    async fn borrowed_phone_is_only_a_camera() {
        let engine = Engine::new(Db::open_in_memory().unwrap());
        let server = start(engine.clone(), Config::new("T", 0)).await.unwrap();
        let pin = Pairing::load(&engine.db()).unwrap().pin;
        let (mut ws, _) = connect_async(format!("ws://{}/ws", here(&server))).await.unwrap();
        for _ in 0..4 {
            next_msg(&mut ws).await;
        }
        ws.send(TMsg::Text(format!(r#"{{"type":"pair","pin":"{pin}","name":"Visita","camera":true}}"#).into())).await.unwrap();
        let ServerMsg::Paired { token } = next_msg(&mut ws).await else { panic!() };
        assert!(matches!(next_msg(&mut ws).await, ServerMsg::Auth { paired: true, role: Some(Role::Camera), .. }));

        for cmd in [r#"{"type":"next"}"#, r#"{"type":"show_camera","id":"cel1"}"#, r#"{"type":"toggle_mode","mode":"black"}"#] {
            ws.send(TMsg::Text(cmd.into())).await.unwrap();
            let m = next_msg(&mut ws).await;
            assert!(matches!(&m, ServerMsg::Error { message } if message.contains("Só câmera")), "{cmd}: {m:?}");
        }
        for method in ["search_songs", "register_screen"] {
            ws.send(TMsg::Text(format!(r#"{{"type":"request","id":1,"method":"{method}","params":{{"id":"cel-1","role":"preacher"}}}}"#).into())).await.unwrap();
            let m = next_msg(&mut ws).await;
            assert!(matches!(&m, ServerMsg::Reply { error: Some(e), .. } if e.contains("Só câmera")), "{method}: {m:?}");
        }

        let (mut cam, _) = connect_async(format!("ws://{}/camera/publish?token={token}&id=cel1&name=Visita", here(&server))).await.unwrap();
        let mut state = engine.subscribe();
        while state.borrow_and_update().cameras.is_empty() {
            state.changed().await.unwrap();
        }
        let change = |role: Role| {
            let db = engine.db();
            let mut p = Pairing::load(&db).unwrap();
            p.set_role(&token, Some(role));
            p.save(&db).unwrap();
            drop(db);
            server.settings_changed();
        };
        // Virou músico no computador: a câmera sai na hora, sem esperar a conferência de 5 s.
        change(Role::Musician);
        let gone = async { while !matches!(cam.next().await, None | Some(Err(_)) | Some(Ok(TMsg::Close(_)))) {} };
        tokio::time::timeout(std::time::Duration::from_secs(2), gone).await.expect("a câmera devia fechar na hora");
        loop {
            if let ServerMsg::Auth { role, .. } = next_msg(&mut ws).await {
                assert_eq!(role, Some(Role::Musician));
                break;
            }
        }
        assert!(connect_async(format!("ws://{}/camera/publish?token={token}&id=cel1&name=Visita", here(&server))).await.is_err());
    }

    /// O computador diz que abre H.264, recebe o formato e os quadros; não abriu, pede JPEG.
    #[tokio::test]
    async fn phone_camera_in_h264_and_back_to_jpeg() {
        struct Fake(Arc<Mutex<Vec<String>>>, bool);
        impl VideoSink for Fake {
            fn start(&mut self, f: VideoFormat) -> bool {
                self.0.lock().unwrap().push(format!("{}x{} {}", f.width, f.height, f.rotation));
                true
            }
            fn push(&mut self, b: Bytes) {
                self.1 = b.ends_with(b"ruim");
                self.0.lock().unwrap().push(format!("{} bytes", b.len()));
            }
            fn failed(&self) -> bool {
                self.1
            }
            fn listen(&mut self, f: VideoFormat) -> Option<SrtOffer> {
                (f.width == 1280).then(|| SrtOffer { port: 4000, key: "senha".into() })
            }
        }
        let log = Arc::new(Mutex::new(vec![]));
        let l = log.clone();
        let decoder: DecoderFn = Arc::new(move |_, _| Box::new(Fake(l.clone(), false)));
        let engine = Engine::new(Db::open_in_memory().unwrap());
        let server = start(engine.clone(), Config { decoder: Some(decoder), ..Config::new("T", 0) }).await.unwrap();
        let token = {
            let db = engine.db();
            let mut p = Pairing::load(&db).unwrap();
            let pin = p.pin.clone();
            let t = p.pair(&pin, "Celular", 1).unwrap();
            p.save(&db).unwrap();
            t
        };
        let (mut cam, _) = connect_async(format!("ws://{}/camera/publish?token={token}&id=cel1&name=A", here(&server))).await.unwrap();
        assert_eq!(cam.next().await.unwrap().unwrap(), TMsg::Text(r#"{"h264":true,"srt":true,"webrtc":false}"#.into()));
        cam.send(TMsg::Binary(vec![0, 0, 0, 1, 0x65].into())).await.unwrap(); // antes do formato: ignorado
        // Por SRT: a porta e a senha, ou nada, e o celular segue por aqui.
        cam.send(TMsg::Text(r#"{"width":1280,"height":720,"srt":true}"#.into())).await.unwrap();
        assert_eq!(cam.next().await.unwrap().unwrap(), TMsg::Text(r#"{"link":{"key":"senha","port":4000}}"#.into()));
        cam.send(TMsg::Text(r#"{"width":640,"height":360,"srt":true}"#.into())).await.unwrap();
        assert_eq!(cam.next().await.unwrap().unwrap(), TMsg::Text(r#"{"link":null}"#.into()));
        cam.send(TMsg::Text(r#"{"width":99999,"height":720}"#.into())).await.unwrap();
        cam.send(TMsg::Text(r#"{"width":1280,"height":720,"rotation":90}"#.into())).await.unwrap();
        cam.send(TMsg::Binary(vec![0, 0, 0, 1, 0x65, 1].into())).await.unwrap();
        cam.send(TMsg::Binary(b"\0\0\0\x01ruim".to_vec().into())).await.unwrap();
        assert_eq!(cam.next().await.unwrap().unwrap(), TMsg::Text(r#"{"h264":false}"#.into()));
        assert_eq!(*log.lock().unwrap(), ["1280x720 90", "6 bytes", "8 bytes"]);
        cam.send(TMsg::Binary(vec![0xFF, 0xD8, 7].into())).await.unwrap();
        let mut rx = server.camera_frames("cel1").unwrap();
        while rx.borrow_and_update().len() != 3 {
            rx.changed().await.unwrap();
        }
    }

    #[tokio::test]
    async fn roles_and_approval_from_phones() {
        let db = Db::open_in_memory().unwrap();
        let photo = db.add_media(MediaKind::Image, "Batismo", "b.jpg", 1, false).unwrap();
        let mut g = GeneralSettings::default();
        g.remote.project_without_approval = false;
        g.save(&db).unwrap();
        let engine = Engine::new(db);
        let server = start(engine.clone(), Config::new("Teste", 0)).await.unwrap();
        let pin = Pairing::load(&engine.db()).unwrap().pin;

        let (mut ws, _) = connect_async(format!("ws://{}/ws", here(&server))).await.unwrap();
        for _ in 0..4 {
            next_msg(&mut ws).await;
        }
        ws.send(TMsg::Text(format!(r#"{{"type":"pair","pin":"{pin}","name":"Celular da Ana"}}"#).into())).await.unwrap();
        let ServerMsg::Paired { token } = next_msg(&mut ws).await else { panic!() };
        next_msg(&mut ws).await;

        // Mídia do celular espera o computador aprovar.
        let cmd = serde_json::json!({"type": "set_media_layer", "media_id": photo.id}).to_string();
        ws.send(TMsg::Text(cmd.clone().into())).await.unwrap();
        let m = next_msg(&mut ws).await;
        assert!(matches!(m, ServerMsg::Notice { .. }), "{m:?}");
        let ServerMsg::State { state } = next_msg(&mut ws).await else { panic!() };
        assert_eq!(state.pending.len(), 1);
        assert_eq!(state.pending[0].label, "Foto: Batismo");
        assert_eq!(state.pending[0].device, "Celular da Ana");
        assert!(state.live_media.is_none());
        // Aprovar é do computador, não do operador pelo celular.
        let id = state.pending[0].id;
        ws.send(TMsg::Text(serde_json::json!({"type": "approve_pending", "id": id}).to_string().into())).await.unwrap();
        assert!(matches!(next_msg(&mut ws).await, ServerMsg::Error { .. }));
        engine.apply(Command::ApprovePending { id }).unwrap();
        let ServerMsg::State { state } = next_msg(&mut ws).await else { panic!() };
        let state = if state.live_media.is_none() {
            let ServerMsg::State { state } = next_msg(&mut ws).await else { panic!() };
            state
        } else {
            state
        };
        assert_eq!(state.live_media.unwrap().file, "b.jpg");

        // Função "Só tela": não manda nada.
        {
            let db = engine.db();
            let mut p = Pairing::load(&db).unwrap();
            p.set_role(&token, Some(Role::Display));
            p.save(&db).unwrap();
        }
        server.settings_changed();
        assert!(matches!(next_msg(&mut ws).await, ServerMsg::Settings { .. }));
        assert!(matches!(next_msg(&mut ws).await, ServerMsg::Auth { role: Some(Role::Display), .. }));
        ws.send(TMsg::Text(r#"{"type":"clear_live"}"#.into())).await.unwrap();
        let ServerMsg::Error { message } = next_msg(&mut ws).await else { panic!() };
        assert!(message.contains("Só tela"), "{message}");
    }
}
