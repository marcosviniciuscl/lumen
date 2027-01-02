//! Bastidores do culto: o que os retornos (pregador e técnico) mostram além
//! do telão, e a configuração de cada saída (telão, retornos, TV do hall...).

use serde::{Deserialize, Serialize};

use crate::{Db, Result};

/// Cronômetro que continua certo em qualquer tela: cada uma calcula
/// `elapsed_ms + (agora − at_ms)` enquanto está rodando.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Timer {
    pub running: bool,
    /// Tempo acumulado até `at_ms`.
    pub elapsed_ms: u64,
    pub at_ms: u64,
    /// Meta (0 = sem meta).
    pub goal_ms: u64,
}

impl Default for Timer {
    fn default() -> Self {
        Self { running: false, elapsed_ms: 0, at_ms: 0, goal_ms: 40 * 60_000 }
    }
}

impl Timer {
    pub fn elapsed_at(&self, now: u64) -> u64 {
        if self.running {
            self.elapsed_ms + now.saturating_sub(self.at_ms)
        } else {
            self.elapsed_ms
        }
    }
    pub fn start(&mut self, now: u64) {
        if !self.running {
            self.running = true;
            self.at_ms = now;
        }
    }
    pub fn pause(&mut self, now: u64) {
        self.elapsed_ms = self.elapsed_at(now);
        self.at_ms = now;
        self.running = false;
    }
    pub fn reset(&mut self, now: u64) {
        self.elapsed_ms = 0;
        self.at_ms = now;
    }
}

/// Recado do técnico para o pregador/louvor (só aparece nos retornos).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StageMessage {
    pub text: String,
    pub at_ms: u64,
}

/// Números do culto para o retorno técnico.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ServiceStats {
    pub slides: u32,
    pub songs: u32,
    pub verses: u32,
    pub videos: u32,
    /// Tempo com letra de música no ar (louvor), acumulado.
    pub worship_ms: u64,
    /// Desde quando a letra atual está no ar (para somar ao `worship_ms`).
    pub worship_since: Option<u64>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Stage {
    pub message: Option<StageMessage>,
    /// Cronômetro da pregação.
    pub preach: Timer,
    /// Quando o culto começou (primeira coisa posta no ar).
    pub service_started_ms: Option<u64>,
    pub stats: ServiceStats,
}

// ---------- Saídas ----------

/// O que uma tela mostra.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OutputRole {
    /// Igual ao telão: papel de parede, mídia, texto, interativos.
    #[default]
    Presentation,
    /// Retorno do pregador: texto atual, próximo, cronômetro, hora, recado.
    Preacher,
    /// Retorno técnico: ao vivo, próximo, fila, sistema, tempos, estatísticas.
    Technical,
}

/// Camadas que uma tela de apresentação mostra.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct OutputLayers {
    /// Papel de parede e foto/vídeo.
    pub media: bool,
    /// Letra, Bíblia, textos.
    pub text: bool,
    /// Relógio no canto.
    pub clock: bool,
}

impl Default for OutputLayers {
    fn default() -> Self {
        Self { media: true, text: true, clock: false }
    }
}

/// Tamanho do vídeo que o celular no modo tela recebe.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScreenQuality {
    /// O maior que a rede aguentar; baixa sozinho quando ela piora.
    #[default]
    Auto,
    P720,
    P1080,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct OutputConfig {
    /// `main` é o telão principal; as outras recebem um id curto.
    pub id: String,
    pub name: String,
    pub role: OutputRole,
    /// Nome do monitor (HDMI). `None`: janela comum.
    pub monitor: Option<String>,
    /// Abre sozinha quando o Lumen inicia.
    pub auto_open: bool,
    pub layers: OutputLayers,
    /// Margem segura em % (TVs que cortam a borda).
    pub safe_margin: u8,
    /// Escala do texto em %.
    pub text_scale: u16,
    /// Tela pela rede: TV, celular ou outro computador abre o endereço no
    /// navegador (sem monitor nem janela aqui).
    pub network: bool,
    /// Segue as cenas (câmera, câmera + versículo...) da tela Cenas.
    pub scenes: bool,
    /// Celular no modo tela: tamanho do vídeo.
    pub quality: ScreenQuality,
}

impl Default for OutputConfig {
    fn default() -> Self {
        Self {
            id: "main".into(),
            name: "Telão principal".into(),
            role: OutputRole::Presentation,
            monitor: None,
            auto_open: true,
            layers: OutputLayers::default(),
            safe_margin: 0,
            text_scale: 100,
            network: false,
            scenes: false,
            quality: ScreenQuality::Auto,
        }
    }
}

const OUTPUTS_KEY: &str = "outputs";

/// Lista de saídas configuradas; sempre tem o telão principal primeiro.
pub fn load_outputs(db: &Db) -> Result<Vec<OutputConfig>> {
    let mut list: Vec<OutputConfig> = match db.setting(OUTPUTS_KEY)? {
        Some(json) => serde_json::from_str(&json).unwrap_or_default(),
        None => vec![],
    };
    list.retain(|o| !o.id.is_empty());
    match list.iter().position(|o| o.id == "main") {
        Some(0) => {}
        Some(i) => {
            let m = list.remove(i);
            list.insert(0, m);
        }
        None => list.insert(0, OutputConfig::default()),
    }
    Ok(list)
}

pub fn save_outputs(db: &Db, list: &[OutputConfig]) -> Result<()> {
    let mut ids = std::collections::HashSet::new();
    if list.iter().any(|o| o.id.is_empty() || !ids.insert(o.id.as_str())) {
        return Err(crate::Error::Invalid("saídas com id repetido".into()));
    }
    let sane: Vec<OutputConfig> = list
        .iter()
        .cloned()
        .map(|mut o| {
            o.safe_margin = o.safe_margin.min(20);
            o.text_scale = o.text_scale.clamp(50, 200);
            // O telão principal é sempre uma janela daqui; tela pela rede não
            // tem monitor nem abre sozinha (quem abre é o aparelho).
            if o.id == "main" {
                o.network = false;
            }
            // Cenas só na apresentação (retornos têm desenho próprio).
            if o.role != OutputRole::Presentation {
                o.scenes = false;
            }
            if o.network {
                o.monitor = None;
                o.auto_open = false;
            }
            o
        })
        .collect();
    db.set_setting(OUTPUTS_KEY, &serde_json::to_string(&sane)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timer_runs_pauses_and_resets() {
        let mut t = Timer::default();
        t.start(1_000);
        assert_eq!(t.elapsed_at(4_000), 3_000);
        t.pause(5_000);
        assert_eq!(t.elapsed_at(99_000), 4_000);
        t.start(10_000);
        assert_eq!(t.elapsed_at(11_000), 5_000);
        t.reset(12_000);
        assert_eq!(t.elapsed_at(13_000), 1_000);
    }

    #[test]
    fn outputs_always_start_with_main() {
        let db = Db::open_in_memory().unwrap();
        let l = load_outputs(&db).unwrap();
        assert_eq!(l.len(), 1);
        assert_eq!(l[0].id, "main");

        let p = OutputConfig { id: "p1".into(), name: "Pregador".into(), role: OutputRole::Preacher, text_scale: 999, ..Default::default() };
        save_outputs(&db, std::slice::from_ref(&p)).unwrap();
        let l = load_outputs(&db).unwrap();
        assert_eq!(l.iter().map(|o| o.id.as_str()).collect::<Vec<_>>(), ["main", "p1"]);
        assert_eq!(l[1].text_scale, 200);
        assert!(save_outputs(&db, &[p.clone(), p]).is_err());
    }
}
