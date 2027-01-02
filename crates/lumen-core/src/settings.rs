//! Configurações gerais, preenchidas pelo assistente inicial.

use serde::{Deserialize, Serialize};

use std::collections::BTreeMap;

use crate::pairing::Role;
use crate::style::TextStyle;
use crate::{Db, Result};

const SETTING_KEY: &str = "general";

/// Aparência da tela do operador (o telão não muda).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Theme {
    #[default]
    Dark,
    Light,
    /// Segue o tema claro/escuro do sistema operacional.
    System,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct GeneralSettings {
    /// Aparece na tela de logo e no app do celular.
    pub church_name: String,
    /// Nome com que este computador aparece no celular.
    pub computer_name: String,
    /// Permite celulares e telas Wi-Fi conectarem.
    pub remote_enabled: bool,
    /// Nome do monitor do telão, para abrir sozinho nas próximas vezes.
    pub output_monitor: Option<String>,
    /// Abrir o telão automaticamente quando o programa iniciar.
    pub auto_open_output: bool,
    pub theme: Theme,
    /// O assistente inicial foi concluído.
    pub setup_done: bool,
    /// Mostra a coluna "Ordem do culto" na tela do operador. Desligado por
    /// padrão: nem toda igreja monta o culto com antecedência.
    pub show_service: bool,
    /// Como o texto aparece no telão (Texto e slides).
    pub text: TextStyle,
    /// Slide vazio no fim de cada música (o telão limpa sozinho ao passar).
    pub song_blank_end: bool,
    /// Vídeo que não repete fica no último quadro ao terminar (senão some).
    pub video_end_hold: bool,
    /// Vídeo importado num formato pesado (AV1 e outros) é convertido sozinho para H.264.
    /// Desligado: a Mídia mostra o botão "Converter".
    pub auto_convert: bool,
    /// O que é projetado direto do celular também é guardado na Mídia, para a próxima vez abrir do
    /// computador. Ligado por padrão (pedido do usuário).
    pub keep_phone_media: bool,
    /// Fechar a janela do operador deixa o Lumen na bandeja (perto do relógio),
    /// com os telões abertos, em vez de sair. Desligado por padrão.
    pub close_to_tray: bool,
    /// Enquanto o Lumen está aberto, a tela do computador não apaga sozinha
    /// (nem entra o descanso de tela). Ligado por padrão.
    pub keep_screen_on: bool,
    /// Enquanto o Lumen está aberto, o computador não suspende nem hiberna
    /// sozinho. Ligado por padrão.
    pub keep_awake: bool,
    /// A contagem regressiva que zerou sai do telão sozinha 10 s depois
    /// (`Engine::tick`). Ligado por padrão.
    pub countdown_auto_off: bool,
    /// Por onde sai o som (música e vídeos): o `name` de um aparelho da libmpv.
    /// `None` = o padrão do sistema.
    pub audio_device: Option<String>,
    /// Saída do técnico: por onde sai o som do Visualizar, da Mídia. `None` = mudo (nunca vai
    /// para a caixa de som da igreja).
    pub tech_device: Option<String>,
    /// Saídas a mais, para onde vai cada som e os volumes (tela de Som, `mixer.rs`).
    pub sound: crate::mixer::SoundSettings,
    /// Começo suave: em quantos ms o som do vídeo e da música sobe ao começar (0 = na hora).
    pub sound_fade_ms: u16,
    /// Quiz pelo celular pela internet: o link público é criado ao começar o quiz
    /// (ligado por padrão; quase nunca a igreja tem todos no mesmo Wi-Fi).
    /// Desligado = só a rede local.
    pub quiz_public: bool,
    /// Sons do quiz no telão (tique-taque nas contagens, passagem, plim, fanfarra).
    /// Ligado por padrão.
    pub quiz_sound: bool,
    /// Volume dos sons do quiz, de 0 a 100.
    pub quiz_volume: u8,
    /// Barra de status embaixo da janela do operador (telões, som, celulares, processador,
    /// bateria, hora). Ligada por padrão.
    pub status_bar: bool,
    /// Com o telão aberto no projetor, o mouse não passa para lá (`mouse.rs`). Ligado por padrão.
    pub keep_mouse_out: bool,
    /// O que os celulares podem fazer (Controle remoto).
    pub remote: RemoteSettings,
    pub network: NetworkSettings,
    pub backup: BackupSettings,
    pub controls: Controls,
    pub log_level: LogLevel,
    /// Modo de depuração: anota tudo (comandos, aparelhos, telões, erros da
    /// tela) para mandar num relatório de erro. Desligado por padrão; ligado,
    /// vale mais que o `log_level`.
    pub debug_mode: bool,
}

/// Controle remoto (prancha 13c).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct RemoteSettings {
    /// Celulares podem enviar fotos, vídeos e músicas.
    pub allow_upload: bool,
    /// Um aparelho pode pausar/parar a mídia que outro pôs no ar.
    pub control_others: bool,
    /// Avisa quem pôs a mídia no ar quando outro aparelho mexe nela.
    pub notify_sender: bool,
    /// Desligado: o operador aprova cada mídia do celular antes do telão.
    pub project_without_approval: bool,
    /// Dias que a mídia enviada pelo celular fica guardada (0 = sempre).
    pub keep_days: u32,
    /// Função de quem parear daqui em diante (e dos que seguem o padrão).
    pub default_role: Role,
    /// Como a câmera do celular vai pelo Wi-Fi (pelo cabo USB vai sempre direto).
    pub camera_link: CameraLink,
    /// O que "Apagar a tela" faz no celular que está filmando.
    pub screen_off: ScreenOff,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScreenOff {
    /// Tela preta com o brilho no mínimo.
    #[default]
    Dim,
    /// Bloqueia a tela e continua filmando; o celular precisa autorizar uma vez.
    Lock,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CameraLink {
    /// Aguenta melhor rede ruim.
    #[default]
    Srt,
    /// Menos atraso; baixa a qualidade sozinho.
    Webrtc,
}

impl Default for RemoteSettings {
    fn default() -> Self {
        Self {
            allow_upload: true,
            control_others: true,
            notify_sender: true,
            project_without_approval: true,
            keep_days: 30,
            default_role: Role::Operator,
            camera_link: CameraLink::Srt,
            screen_off: ScreenOff::Dim,
        }
    }
}

/// Servidor de rede (Desempenho e rede).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct NetworkSettings {
    pub port: u16,
    /// Anuncia o computador na rede (o app acha sozinho).
    pub mdns: bool,
    /// Endereço deste computador mostrado nos QR codes (`None` = automático).
    pub interface: Option<String>,
}

impl Default for NetworkSettings {
    fn default() -> Self {
        Self { port: 7070, mdns: true, interface: None }
    }
}

/// Cópia de segurança (Backup e sincronização).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct BackupSettings {
    /// Faz uma cópia por dia, ao abrir o programa.
    pub auto: bool,
    /// Pasta das cópias automáticas (ex.: dentro do Google Drive ou Dropbox).
    pub dir: Option<String>,
    /// Quantas cópias automáticas guardar.
    pub keep: u8,
    /// Leva também fotos, vídeos e músicas (pode ficar grande).
    pub include_media: bool,
}

impl Default for BackupSettings {
    fn default() -> Self {
        Self { auto: false, dir: None, keep: 10, include_media: false }
    }
}

/// Atalhos de teclado e controle MIDI (pedaleira, teclado, mesa).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Controls {
    /// Ação → tecla (`KeyboardEvent.code` com modificadores, ex.: "Ctrl+KeyK").
    /// Ações que não estão aqui usam a tecla padrão.
    pub keys: BTreeMap<String, String>,
    /// Mensagem MIDI → ação.
    pub midi: Vec<MidiBinding>,
    /// Aparelho MIDI escolhido (`None` = todos).
    pub midi_device: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MidiBinding {
    /// "note:<canal>:<nota>", "cc:<canal>:<controle>" ou "pc:<canal>:<programa>".
    pub message: String,
    pub action: String,
}

/// Quanto o programa anota no arquivo de registro.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LogLevel {
    Errors,
    #[default]
    Normal,
    Verbose,
}

impl LogLevel {
    /// Filtro do `tracing` (o `RUST_LOG` do ambiente ganha, se houver).
    pub fn filter(self) -> &'static str {
        match self {
            LogLevel::Errors => "warn",
            LogLevel::Normal => "info",
            LogLevel::Verbose => "debug,wgpu_core=info,wgpu_hal=info,naga=info,cosmic_text=info,hyper=info,tungstenite=info,mdns_sd=info",
        }
    }
}

/// Filtro do modo de depuração: tudo do Lumen (até `trace`); as bibliotecas
/// ficam no normal (`info`), senão a descoberta na rede (mDNS) e a placa de
/// vídeo enchem o registro em segundos.
pub const DEBUG_FILTER: &str = "info,lumen=trace,lumen_core=trace,lumen_server=trace,lumen_render=trace,lumen_desktop=trace";

impl GeneralSettings {
    /// Filtro do `tracing` conforme o modo de depuração e o nível de log.
    pub fn log_filter(&self) -> &'static str {
        if self.debug_mode {
            DEBUG_FILTER
        } else {
            self.log_level.filter()
        }
    }
}

impl Default for GeneralSettings {
    fn default() -> Self {
        Self {
            church_name: String::new(),
            computer_name: "Lumen".into(),
            remote_enabled: true,
            output_monitor: None,
            auto_open_output: true,
            theme: Theme::Dark,
            setup_done: false,
            show_service: false,
            text: TextStyle::default(),
            song_blank_end: false,
            video_end_hold: false,
            auto_convert: false,
            keep_phone_media: true,
            close_to_tray: false,
            keep_screen_on: true,
            keep_awake: true,
            countdown_auto_off: true,
            audio_device: None,
            tech_device: None,
            sound: Default::default(),
            sound_fade_ms: 1500,
            quiz_public: true,
            quiz_sound: true,
            quiz_volume: 80,
            status_bar: true,
            keep_mouse_out: true,
            remote: RemoteSettings::default(),
            network: NetworkSettings::default(),
            backup: BackupSettings::default(),
            controls: Controls::default(),
            log_level: LogLevel::default(),
            debug_mode: false,
        }
    }
}

impl GeneralSettings {
    pub fn load(db: &Db) -> Result<Self> {
        Ok(match db.setting(SETTING_KEY)? {
            Some(json) => serde_json::from_str(&json)?,
            None => Self::default(),
        })
    }

    pub fn save(&self, db: &Db) -> Result<()> {
        db.set_setting(SETTING_KEY, &serde_json::to_string(self)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn debug_mode_wins_over_log_level_and_parses() {
        let mut g = GeneralSettings { log_level: LogLevel::Errors, ..Default::default() };
        assert_eq!(g.log_filter(), "warn");
        g.debug_mode = true;
        assert_eq!(g.log_filter(), DEBUG_FILTER);
        // O filtro tem que ser válido para o tracing (uma vírgula a mais e nada é anotado).
        for d in DEBUG_FILTER.split(',') {
            assert!(!d.trim().is_empty() && !d.contains(' '), "diretiva ruim: {d:?}");
        }
    }

    #[test]
    fn defaults_then_save() {
        let db = Db::open_in_memory().unwrap();
        let mut g = GeneralSettings::load(&db).unwrap();
        assert!(!g.setup_done && g.remote_enabled);
        g.church_name = "Igreja Esperança".into();
        g.theme = Theme::Light;
        g.setup_done = true;
        g.save(&db).unwrap();
        assert_eq!(GeneralSettings::load(&db).unwrap(), g);
    }

    #[test]
    fn old_json_without_theme_is_dark() {
        let g: GeneralSettings = serde_json::from_str(r#"{"church_name":"X","setup_done":true}"#).unwrap();
        assert_eq!(g.theme, Theme::Dark);
        // Configuração de antes das opções: a tela não apaga e o computador não dorme.
        assert!(g.keep_screen_on && g.keep_awake);
        assert!(g.countdown_auto_off && g.keep_mouse_out);
    }
}
