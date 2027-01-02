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
    /// Slide em imagem (apresentação importada): arquivo na pasta de mídia.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image: Option<String>,
    /// O que é o rodapé: o telão esconde a referência ou o nome da música
    /// conforme Configurações › Texto e slides.
    #[serde(default, skip_serializing_if = "FooterKind::is_other")]
    pub footer_kind: FooterKind,
    /// Cifra deste slide (letra com os acordes em cima), no tom do culto.
    /// Vazia em músicas sem cifra e em tudo que não é música.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub chords: Vec<crate::chords::ChordRow>,
}

impl Slide {
    pub fn new(label: impl Into<String>, text: impl Into<String>) -> Self {
        Self { label: label.into(), text: text.into(), footer: None, image: None, footer_kind: FooterKind::Other, chords: Vec::new() }
    }

    /// Rodapé que aparece com este estilo.
    pub fn visible_footer(&self, style: &crate::style::TextStyle) -> Option<&str> {
        let show = match self.footer_kind {
            FooterKind::Other => true,
            FooterKind::Reference => style.show_reference,
            FooterKind::SongInfo => style.show_song_info,
        };
        self.footer.as_deref().filter(|f| show && !f.trim().is_empty())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FooterKind {
    /// Sempre aparece.
    #[default]
    Other,
    /// Referência do versículo.
    Reference,
    /// Nome e autor da música.
    SongInfo,
}

impl FooterKind {
    pub fn is_other(&self) -> bool {
        *self == FooterKind::Other
    }
}

/// Mídia do celular esperando o operador aprovar (Controle remoto ›
/// "Projetar sem aprovação do computador" desligado).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Pending {
    pub id: Uuid,
    /// Nome do aparelho que pediu.
    pub device: String,
    /// O que vai ao ar: "Foto: Batismo.jpg".
    pub label: String,
    pub command: Box<crate::engine::Command>,
    pub at_ms: u64,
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
    /// PowerPoint/PDF importado.
    Presentation,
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
    /// Tom e andamento (itens `Song`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub song: Option<SongMeta>,
    /// Entrou na hora (projetado direto da Bíblia, Músicas, Mídia ou Ctrl+K), não montado com
    /// "Adicionar ao culto". Sai da ordem do culto quando o Lumen abre num dia novo.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub adhoc: bool,
}

/// Dados de uma música no culto.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct SongMeta {
    /// Tom da música na biblioteca (ou o do primeiro acorde, se não tiver).
    #[serde(default)]
    pub key: String,
    /// Tom neste culto; vazio = o original. A cifra dos slides já vem nele.
    #[serde(default)]
    pub play_key: String,
    /// Batidas por minuto (0 = não informado).
    #[serde(default)]
    pub bpm: u32,
    #[serde(default)]
    pub ccli: String,
}

impl SongMeta {
    /// Tom em que a cifra está agora.
    pub fn current_key(&self) -> &str {
        if self.play_key.is_empty() { &self.key } else { &self.play_key }
    }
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
    /// Volume com que entra no ar (0–100). `None`: o que estiver no controle.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub volume: Option<u8>,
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

    /// Volume agora, com o começo suave: no início do arquivo sobe do silêncio até `volume` em
    /// `fade_ms`. Só no começo: voltar da pausa ou repetir não abaixa o som de novo.
    pub fn level_at(&self, now_ms: u64, fade_ms: u64) -> u8 {
        let pos = self.position_at(now_ms);
        if pos >= fade_ms {
            return self.volume;
        }
        (self.volume as u64 * pos / fade_ms) as u8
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

/// Câmera de um celular conectada agora (transmite pela rede).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Camera {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PhoneLoad {
    /// `MediaRef::file` no ar.
    pub file: String,
    /// Quanto já foi guardado no computador, em milésimos (`None`: sem guardar cópia).
    pub loaded: Option<u16>,
    /// O player parou esperando a rede.
    pub waiting: bool,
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
    /// Vídeo ou música que vem do celular: quanto já chegou e se está esperando.
    #[serde(default)]
    pub phone_load: Vec<PhoneLoad>,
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
    /// Cenas (modelos, vagas de câmera, nome do pregador).
    #[serde(default)]
    pub scene_set: crate::scenes::SceneSet,
    /// Prévia e ar de cada saída que segue as cenas.
    #[serde(default)]
    pub buses: Vec<crate::scenes::Bus>,
    /// Contagem, quiz e sorteio.
    #[serde(default)]
    pub interactive: crate::interactive::Interactive,
    pub mode: OutputMode,
    /// Nível 0, papel de parede: embaixo de tudo. Aparece quando nada está no
    /// ar (ou quando um vídeo/imagem sai). É configuração: muda raramente.
    #[serde(default)]
    pub wallpaper: Background,
    /// Última versão da Bíblia escolhida (sigla, "ARC"). Vale na tela da Bíblia, no Ctrl+K, na busca
    /// do Ao vivo e no pedido sem versão (celular). Vazio = a primeira instalada.
    #[serde(default)]
    pub bible_version: String,
    pub transition: Transition,
    pub transition_ms: u32,
    /// Bastidores: recado ao pregador, cronômetro, estatísticas (só retornos).
    #[serde(default)]
    pub stage: crate::stage::Stage,
    /// Pedidos de celulares esperando aprovação.
    #[serde(default)]
    pub pending: Vec<Pending>,
    /// Ordem das camadas no telão, de baixo para cima: a última colocada no
    /// ar fica por cima (ver `engine::restack`).
    #[serde(default = "default_stack")]
    pub stack: Vec<Layer>,
}

/// O que pode cobrir o resto no telão. Papel de parede fica sempre embaixo;
/// logo, relógio e aviso, sempre por cima.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Layer {
    /// Foto, vídeo ou câmera.
    Media,
    /// Letra, Bíblia, texto, slide de apresentação.
    Text,
    /// Contagem, quiz, sorteio.
    Interactive,
}

impl Layer {
    pub const ALL: [Layer; 3] = [Layer::Media, Layer::Text, Layer::Interactive];
}

/// A ordem de antes da pilha dinâmica.
pub fn default_stack() -> Vec<Layer> {
    Layer::ALL.to_vec()
}

impl LiveState {
    /// As três camadas de baixo para cima (lista estragada vira a padrão).
    pub fn layers(&self) -> [Layer; 3] {
        match self.stack.as_slice() {
            [a, b, c] if a != b && b != c && a != c => [*a, *b, *c],
            _ => Layer::ALL,
        }
    }

    /// `a` está por cima de `b`?
    pub fn above(&self, a: Layer, b: Layer) -> bool {
        let l = self.layers();
        l.iter().position(|x| *x == a) > l.iter().position(|x| *x == b)
    }

    /// Põe por cima de tudo.
    pub fn raise(&mut self, l: Layer) {
        let mut v = self.layers().to_vec();
        v.retain(|x| *x != l);
        v.push(l);
        self.stack = v;
    }

    /// Põe embaixo de tudo (fundo em loop).
    pub fn lower(&mut self, l: Layer) {
        let mut v = self.layers().to_vec();
        v.retain(|x| *x != l);
        v.insert(0, l);
        self.stack = v;
    }
}

impl Default for LiveState {
    fn default() -> Self {
        Self {
            phone_load: vec![],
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
            scene_set: Default::default(),
            buses: vec![],
            interactive: Default::default(),
            mode: OutputMode::Normal,
            wallpaper: Background::default(),
            bible_version: String::new(),
            transition: Transition::Fade,
            transition_ms: 300,
            stage: Default::default(),
            pending: vec![],
            stack: default_stack(),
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
    /// Letra no formato do Lumen (ver [`crate::song`]), com ou sem cifra.
    pub lyrics: String,
    /// Batidas por minuto (0 = não informado).
    #[serde(default)]
    pub bpm: u32,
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
