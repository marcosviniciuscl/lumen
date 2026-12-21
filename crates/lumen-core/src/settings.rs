//! Configurações gerais, preenchidas pelo assistente inicial.

use serde::{Deserialize, Serialize};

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
    }
}
