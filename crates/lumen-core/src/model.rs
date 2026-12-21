//! Tipos compartilhados entre núcleo, interface, servidor e telões.
//! Tudo é serializável: o mesmo JSON vai para a interface (Tauri) e para os
//! clientes de rede (app Android, navegador, Lumen Player).

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::media::MediaKind;

/// Um slide pronto para ser desenhado.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Slide {
    /// Rótulo curto exibido para o operador: "Verso 1", "Coro", "23:1".
    pub label: String,
    /// Texto principal. Quebras de linha são respeitadas.
    pub text: String,
    /// Linha de rodapé opcional: "SALMOS 23:1 · NVI".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub footer: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ItemKind {
    Song,
    Bible,
    Text,
    Image,
    Video,
    Audio,
}

/// Um item da ordem do culto.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ServiceItem {
    pub id: Uuid,
    pub kind: ItemKind,
    pub title: String,
    #[serde(default)]
    pub subtitle: String,
    /// Id de origem (música no banco, referência bíblica...), se houver.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    pub slides: Vec<Slide>,
    /// Imagem ou vídeo (itens `Image`/`Video`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub media: Option<MediaRef>,
}

/// Mídia dentro de um item do culto ou no ar. `file` e `thumb` são nomes de
/// arquivo dentro da pasta de mídia.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MediaRef {
    pub id: i64,
    pub kind: MediaKind,
    pub file: String,
    #[serde(default)]
    pub thumb: Option<String>,
    #[serde(default)]
    pub looped: bool,
    #[serde(default)]
    pub duration_ms: u64,
    /// Nome na biblioteca (para quem controla saber o que está tocando).
    #[serde(default)]
    pub name: String,
}

/// Reprodução do vídeo no ar. Quem toca calcula a posição atual como
/// `position_ms + (agora - at_ms)` quando `playing`; assim todos os telões
/// (e o app no celular) ficam sincronizados sem mandar a posição toda hora.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Playback {
    pub playing: bool,
    pub position_ms: u64,
    /// Relógio (ms desde 1970) em que `position_ms` valia.
    pub at_ms: u64,
    /// 0–100.
    pub volume: u8,
    pub muted: bool,
}

impl Default for Playback {
    fn default() -> Self {
        Self { playing: false, position_ms: 0, at_ms: 0, volume: 100, muted: false }
    }
}

impl Playback {
    /// Posição agora (ms).
    pub fn position_at(&self, now_ms: u64) -> u64 {
        if self.playing {
            self.position_ms + now_ms.saturating_sub(self.at_ms)
        } else {
            self.position_ms
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Service {
    pub name: String,
    pub items: Vec<ServiceItem>,
}

/// Aponta para um slide dentro da ordem do culto.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cursor {
    pub item: Uuid,
    pub slide: usize,
}

/// O que a saída principal está mostrando além do slide.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OutputMode {
    /// Todas as camadas (normal).
    #[default]
    Normal,
    /// Esconde só o texto, nível 2 (F1 / "Limpar").
    Clear,
    /// Só o papel de parede: esconde mídia e texto (F2).
    Background,
    /// Logo da igreja (F3).
    Logo,
    /// Tela preta (F4).
    Black,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Background {
    Gradient { from: String, to: String },
    Color { color: String },
    /// Imagem da biblioteca (`file` dentro da pasta de mídia).
    Image { file: String },
    /// Vídeo da biblioteca, sem som e em loop. Em computador fraco (modo
    /// leve) os telões mostram só a miniatura parada.
    Video { file: String, #[serde(default)] thumb: Option<String> },
}

impl Default for Background {
    fn default() -> Self {
        Background::Gradient { from: "#141B3A".into(), to: "#3B1F52".into() }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Transition {
    Cut,
    Fade,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Alert {
    pub text: String,
}

/// Câmera de um celular conectada agora (transmite pela rede).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Camera {
    pub id: String,
    pub name: String,
}

/// Como uma saída que segue as cenas (transmissão) monta a imagem.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SceneLayout {
    /// Igual ao telão.
    #[default]
    Projection,
    /// Só a câmera, tela cheia.
    Camera,
    /// Câmera com a letra/versículo numa faixa embaixo.
    CameraCaption,
    /// Só a faixa com o texto, fundo transparente (por cima da câmera do OBS).
    Caption,
    /// Câmera e projeção lado a lado.
    SideBySide,
    /// Projeção com a câmera pequena no canto.
    Pip,
}

/// Cena ao vivo das saídas de transmissão.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Scene {
    pub layout: SceneLayout,
    /// Câmera usada (celular ou do computador). Se ela não estiver
    /// conectada, a saída mostra a projeção.
    pub camera: Option<String>,
}

/// Estado completo ao vivo. É a única coisa que telões e controles precisam.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LiveState {
    /// Aumenta a cada mudança; clientes usam para ignorar mensagens velhas.
    pub revision: u64,
    pub service: Service,
    pub preview: Option<Cursor>,
    pub live: Option<Cursor>,
    /// Slides resolvidos, para quem só desenha não precisar da ordem do culto.
    pub preview_slide: Option<Slide>,
    pub live_slide: Option<Slide>,
    /// Mídia do item na prévia.
    #[serde(default)]
    pub preview_media: Option<MediaRef>,
    /// Nível 1: foto ou vídeo no ar (inclui fundos em loop). Fica até ser
    /// trocado ou retirado; o texto (nível 2) é desenhado por cima.
    #[serde(default)]
    pub live_media: Option<MediaRef>,
    /// Item da ordem do culto que pôs a mídia no ar (se veio de lá).
    #[serde(default)]
    pub live_media_item: Option<Uuid>,
    #[serde(default)]
    pub playback: Playback,
    /// Música tocando (só som; não muda o telão).
    #[serde(default)]
    pub live_audio: Option<MediaRef>,
    #[serde(default)]
    pub live_audio_item: Option<Uuid>,
    #[serde(default)]
    pub audio_playback: Playback,
    /// Câmeras de celular conectadas (somem quando o celular desconecta).
    #[serde(default)]
    pub cameras: Vec<Camera>,
    /// Câmera no ar: ocupa o nível 1, no lugar da foto ou do vídeo.
    #[serde(default)]
    pub live_camera: Option<String>,
    /// Cena das saídas de transmissão (o telão não muda).
    #[serde(default)]
    pub scene: Scene,
    pub mode: OutputMode,
    /// Nível 0, papel de parede: embaixo de tudo. Aparece quando nada está no
    /// ar (ou quando um vídeo/imagem sai). É configuração: muda raramente.
    #[serde(default)]
    pub wallpaper: Background,
    pub transition: Transition,
    pub transition_ms: u32,
    pub alert: Option<Alert>,
    /// Bastidores: recado ao pregador, cronômetro, estatísticas (só retornos).
    #[serde(default)]
    pub stage: crate::stage::Stage,
}

impl Default for LiveState {
    fn default() -> Self {
        Self {
            revision: 0,
            service: Service { name: "Culto".into(), items: vec![] },
            preview: None,
            live: None,
            preview_slide: None,
            live_slide: None,
            preview_media: None,
            live_media: None,
            live_media_item: None,
            playback: Playback::default(),
            live_audio: None,
            live_audio_item: None,
            audio_playback: Playback::default(),
            cameras: vec![],
            live_camera: None,
            scene: Scene::default(),
            mode: OutputMode::Normal,
            wallpaper: Background::default(),
            transition: Transition::Fade,
            transition_ms: 300,
            alert: None,
            stage: Default::default(),
        }
    }
}

/// Música da biblioteca.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Song {
    pub id: i64,
    pub title: String,
    #[serde(default)]
    pub artist: String,
    #[serde(default)]
    pub key: String,
    #[serde(default)]
    pub ccli: String,
    /// Letra no formato do Lumen (ver [`crate::song`]).
    pub lyrics: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SongSummary {
    pub id: i64,
    pub title: String,
    pub artist: String,
    pub key: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BibleVersion {
    pub abbrev: String,
    pub name: String,
    /// Aviso de direitos autorais / licença, mostrado junto da versão.
    #[serde(default)]
    pub copyright: String,
    /// Veio junto com o Lumen (licença livre).
    #[serde(default)]
    pub builtin: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Verse {
    pub book: u8,
    pub chapter: u16,
    pub verse: u16,
    pub text: String,
}
