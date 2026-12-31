//! Como o texto aparece no telão (Configurações › Texto e slides, prancha 13a).
//!
//! Vale para os dois desenhos do telão (web e nativo) e para as miniaturas.
//! Os perfis prontos só preenchem estes campos; mexer em qualquer um vira
//! "personalizado".

use serde::{Deserialize, Serialize};

/// Perfil pronto escolhido (ou `Custom` depois de mexer em algo).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TextPreset {
    #[default]
    Standard,
    /// Telão grande / auditório: letra maior.
    BigRoom,
    /// Sala pequena / TV: letra menor, mais linhas.
    SmallRoom,
    /// Foco em transmissão: legenda embaixo, sem cobrir a câmera.
    Broadcast,
    /// Acessibilidade: letra grande sobre faixa escura.
    HighContrast,
    Custom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TextSize {
    /// Começa grande e diminui até caber, sem cortar palavras.
    #[default]
    Auto,
    Small,
    Medium,
    Large,
}

impl TextSize {
    /// Tamanho máximo da letra (px no quadro 1920×1080). Sempre diminui se não couber.
    pub fn max_px(self) -> f32 {
        match self {
            TextSize::Auto => 112.0,
            TextSize::Small => 72.0,
            TextSize::Medium => 92.0,
            TextSize::Large => 132.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TextWeight {
    Normal,
    Semibold,
    #[default]
    Bold,
}

impl TextWeight {
    pub fn css(self) -> u16 {
        match self {
            TextWeight::Normal => 400,
            TextWeight::Semibold => 600,
            TextWeight::Bold => 800,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TextAlign {
    Left,
    #[default]
    Center,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TextPosition {
    Top,
    #[default]
    Middle,
    /// Embaixo, como legenda.
    Bottom,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TextStyle {
    pub preset: TextPreset,
    /// Família da fonte. Se não estiver instalada, usa a do sistema.
    pub font: String,
    pub size: TextSize,
    pub weight: TextWeight,
    pub shadow: bool,
    pub align: TextAlign,
    pub position: TextPosition,
    /// Máximo de linhas por slide nas músicas (0 = livre). Estrofes maiores
    /// são divididas ao usar a música.
    pub max_lines: u8,
    /// Máximo de linhas dos versículos (0 = versículo sempre inteiro). O versículo que não cabe é
    /// dividido em até 3 partes, para a letra ficar grande.
    pub bible_max_lines: u8,
    /// Referência embaixo do versículo ("SALMOS 23:1 · NVI").
    pub show_reference: bool,
    /// Nome e autor da música no primeiro e no último slide.
    pub show_song_info: bool,
    /// Faixa escura atrás do texto (alto contraste).
    pub contrast: bool,
    /// Atrás dos versículos: imagem da biblioteca (`file` na pasta de mídia)
    /// ou nenhuma (`None`: fundo preto liso). Enquanto um versículo está no
    /// ar, ocupa o lugar do papel de parede e da foto/vídeo: nada se mexe atrás
    /// do texto. Vídeo não é aceito (tira a atenção de quem lê).
    pub bible_background: Option<String>,
    /// Músicas e textos com fundo próprio, como os versículos (ligado por padrão): com a letra
    /// no ar, `text_background` toma o lugar do papel de parede e da foto/vídeo. Desligado, a
    /// letra fica sobre o papel de parede.
    pub text_background_on: bool,
    /// Atrás das músicas e textos: imagem da biblioteca (`file` na pasta de mídia) ou `None`
    /// (preto liso). Só vale com `text_background_on`.
    pub text_background: Option<String>,
}

impl Default for TextStyle {
    fn default() -> Self {
        Self::preset(TextPreset::Standard)
    }
}

impl TextStyle {
    pub fn preset(p: TextPreset) -> Self {
        let base = Self {
            preset: p,
            font: "Inter".into(),
            size: TextSize::Auto,
            weight: TextWeight::Bold,
            shadow: true,
            align: TextAlign::Center,
            position: TextPosition::Middle,
            max_lines: 4,
            bible_max_lines: 0,
            show_reference: true,
            show_song_info: false,
            contrast: false,
            bible_background: None,
            text_background_on: true,
            text_background: None,
        };
        match p {
            TextPreset::Standard | TextPreset::Custom => base,
            TextPreset::BigRoom => Self { size: TextSize::Large, ..base },
            TextPreset::SmallRoom => Self { size: TextSize::Medium, weight: TextWeight::Semibold, max_lines: 6, ..base },
            TextPreset::Broadcast => Self { size: TextSize::Small, position: TextPosition::Bottom, max_lines: 2, ..base },
            TextPreset::HighContrast => Self { size: TextSize::Large, shadow: false, contrast: true, max_lines: 2, ..base },
        }
    }

    /// Letras que cabem num pedaço de versículo no tamanho de letra escolhido (`usize::MAX` =
    /// não divide). Estimativa pela largura do texto no telão (1600 de 1920).
    pub fn verse_chars(&self) -> usize {
        if self.bible_max_lines == 0 {
            return usize::MAX;
        }
        let per_line = 1600.0 / (self.size.max_px() * 0.56);
        (per_line * self.bible_max_lines as f32) as usize
    }

    /// Linhas por slide para dividir músicas (`usize::MAX` = livre).
    pub fn lines(&self) -> usize {
        if self.max_lines == 0 { usize::MAX } else { self.max_lines as usize }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bible_background_is_optional_and_kept_out_of_presets() {
        // Configuração antiga, sem o campo: sem fundo.
        let old: TextStyle = serde_json::from_str(r#"{"preset":"big_room","show_reference":false}"#).unwrap();
        assert_eq!(old.bible_background, None);
        assert!(!old.show_reference);
        let with: TextStyle = serde_json::from_str(r#"{"bible_background":"ceu.jpg"}"#).unwrap();
        assert_eq!(with.bible_background.as_deref(), Some("ceu.jpg"));
        assert_eq!(TextStyle::preset(TextPreset::HighContrast).bible_background, None);
    }

    #[test]
    fn songs_have_their_own_background_by_default() {
        // Configuração antiga, sem os campos: fundo próprio ligado, preto liso.
        let old: TextStyle = serde_json::from_str(r#"{"preset":"standard","bible_background":"ceu.jpg"}"#).unwrap();
        assert!(old.text_background_on);
        assert_eq!(old.text_background, None);
        let off: TextStyle = serde_json::from_str(r#"{"text_background_on":false,"text_background":"mar.jpg"}"#).unwrap();
        assert!(!off.text_background_on);
        assert_eq!(off.text_background.as_deref(), Some("mar.jpg"));
    }

    #[test]
    fn presets_and_json() {
        assert_eq!(TextStyle::default().size, TextSize::Auto);
        assert_eq!(TextStyle::preset(TextPreset::Broadcast).position, TextPosition::Bottom);
        assert_eq!(TextStyle { max_lines: 0, ..Default::default() }.lines(), usize::MAX);
        // Campos que faltam vêm do padrão (configurações antigas continuam valendo).
        let s: TextStyle = serde_json::from_str(r#"{"weight":"normal"}"#).unwrap();
        assert_eq!(s.weight, TextWeight::Normal);
        assert!(s.show_reference);
        assert_eq!(serde_json::to_value(TextPreset::HighContrast).unwrap(), "high_contrast");
    }
}
