//! Perfis de desempenho: o que o Lumen liga ou desliga conforme a máquina.
//!
//! Na primeira vez que o programa abre, a máquina é examinada
//! ([`HardwareInfo`]) e um perfil é recomendado ([`recommend`]). O operador
//! pode trocar o perfil ou ajustar cada recurso depois; nesse caso o perfil
//! vira [`Profile::Custom`].

use serde::{Deserialize, Serialize};

use crate::{Db, Result};

const SETTING_KEY: &str = "perf";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Profile {
    /// Computador fraco ou sem placa de vídeo.
    Light,
    Balanced,
    Full,
    /// Ajustado à mão no modo avançado.
    Custom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Resolution {
    P720,
    P1080,
    /// A resolução do próprio monitor (pode ser 4K).
    Native,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PerfSettings {
    pub profile: Profile,
    /// Fade entre slides. Desligado, toda troca é corte seco.
    pub transitions: bool,
    /// Animações da própria interface do operador.
    pub ui_animations: bool,
    /// Sombra e brilho no texto do telão.
    pub text_effects: bool,
    /// Miniaturas dos slides desenhadas como no telão (senão, só texto).
    pub live_thumbnails: bool,
    /// Vídeo como fundo de música.
    pub video_backgrounds: bool,
    /// Quadros por segundo das prévias de câmera no operador e no celular (0 = desligado).
    pub camera_preview_fps: u8,
    /// Quantas saídas podem estar abertas ao mesmo tempo (telão, retornos, transmissão).
    pub max_outputs: u8,
    /// Resolução em que o telão é desenhado.
    pub output_resolution: Resolution,
    /// Usar a placa de vídeo para decodificar vídeos.
    pub hw_decode: bool,
    /// Quantas câmeras podem estar ligadas ao mesmo tempo nas cenas.
    pub max_cameras: u8,
    /// Telões HDMI com o renderizador nativo (wgpu + libmpv). Desligado,
    /// usam a versão web (a mesma das telas pela rede).
    pub native_render: bool,
    /// API gráfica do telão nativo.
    pub render_backend: RenderBackend,
    /// Quadros por segundo dos telões nativos (0 = igual ao monitor).
    pub output_fps: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RenderBackend {
    /// O melhor para a placa (Vulkan, DirectX 12 ou Metal).
    #[default]
    Auto,
    Vulkan,
    Gl,
    Dx12,
}

impl Default for PerfSettings {
    fn default() -> Self {
        Self::for_profile(Profile::Balanced)
    }
}

impl PerfSettings {
    pub fn for_profile(profile: Profile) -> Self {
        match profile {
            Profile::Light => Self {
                profile,
                transitions: false,
                ui_animations: false,
                text_effects: false,
                live_thumbnails: false,
                video_backgrounds: false,
                camera_preview_fps: 1,
                max_outputs: 2,
                output_resolution: Resolution::P720,
                hw_decode: false,
                max_cameras: 1,
                native_render: true,
                render_backend: RenderBackend::Auto,
                output_fps: 0,
            },
            Profile::Balanced | Profile::Custom => Self {
                profile: Profile::Balanced,
                transitions: true,
                ui_animations: true,
                text_effects: true,
                live_thumbnails: true,
                video_backgrounds: true,
                camera_preview_fps: 5,
                max_outputs: 3,
                output_resolution: Resolution::P1080,
                hw_decode: true,
                max_cameras: 2,
                native_render: true,
                render_backend: RenderBackend::Auto,
                output_fps: 0,
            },
            Profile::Full => Self {
                profile,
                transitions: true,
                ui_animations: true,
                text_effects: true,
                live_thumbnails: true,
                video_backgrounds: true,
                camera_preview_fps: 15,
                max_outputs: 6,
                output_resolution: Resolution::Native,
                hw_decode: true,
                max_cameras: 4,
                native_render: true,
                render_backend: RenderBackend::Auto,
                output_fps: 0,
            },
        }
    }

    /// `None` quando o assistente inicial ainda não rodou.
    pub fn load(db: &Db) -> Result<Option<Self>> {
        match db.setting(SETTING_KEY)? {
            Some(json) => Ok(Some(serde_json::from_str(&json)?)),
            None => Ok(None),
        }
    }

    pub fn save(&self, db: &Db) -> Result<()> {
        db.set_setting(SETTING_KEY, &serde_json::to_string(self)?)
    }
}

// ---------- Hardware ----------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GpuKind {
    /// Sem placa de vídeo: tudo é desenhado pelo processador.
    None,
    /// Vídeo integrado ao processador (Intel HD/UHD, AMD Vega…).
    Integrated,
    /// Placa de vídeo dedicada (NVIDIA GeForce, AMD Radeon RX…).
    Dedicated,
    Unknown,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HardwareInfo {
    pub os: String,
    pub cpu: String,
    /// Núcleos lógicos (threads).
    pub threads: u32,
    pub ram_mb: u64,
    pub gpu: GpuKind,
    pub gpu_name: String,
    /// Existe placa de vídeo, mas o driver não funciona e tudo cai para software.
    #[serde(default)]
    pub driver_problem: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Recommendation {
    pub hardware: HardwareInfo,
    pub profile: Profile,
    /// Motivos em português, para mostrar ao operador.
    pub reasons: Vec<String>,
}

/// Classifica a placa de vídeo pelo nome que o sistema ou o navegador informa.
pub fn classify_gpu(name: &str) -> GpuKind {
    let n = name.to_lowercase();
    if n.trim().is_empty() {
        return GpuKind::Unknown;
    }
    const SOFTWARE: &[&str] = &["llvmpipe", "softpipe", "swiftshader", "software", "basic render", "lavapipe"];
    if SOFTWARE.iter().any(|s| n.contains(s)) {
        return GpuKind::None;
    }
    const DEDICATED: &[&str] = &["geforce", "quadro", "rtx", "gtx", "nvidia", "radeon rx", "radeon pro", "arc a"];
    if DEDICATED.iter().any(|s| n.contains(s)) {
        return GpuKind::Dedicated;
    }
    GpuKind::Integrated
}

fn gb(mb: u64) -> String {
    format!("{:.1} GB", mb as f64 / 1024.0).replace('.', ",")
}

/// Escolhe o perfil mais adequado e explica por quê.
pub fn recommend(hw: HardwareInfo) -> Recommendation {
    let mut reasons = Vec::new();
    let mut light = false;

    match hw.gpu {
        GpuKind::None if hw.driver_problem => {
            light = true;
            reasons.push(format!(
                "Placa de vídeo encontrada ({}), mas o driver não está funcionando. Atualize o driver de vídeo e examine de novo",
                short(&hw.gpu_name)
            ));
        }
        GpuKind::None => {
            light = true;
            reasons.push("Sem placa de vídeo: o processador vai desenhar tudo sozinho".into());
        }
        GpuKind::Integrated => reasons.push(format!("Vídeo integrado ({})", short(&hw.gpu_name))),
        GpuKind::Dedicated => reasons.push(format!("Placa de vídeo dedicada ({})", short(&hw.gpu_name))),
        GpuKind::Unknown => reasons.push("Não deu para identificar a placa de vídeo".into()),
    }
    if hw.ram_mb > 0 && hw.ram_mb < 4 * 1024 {
        light = true;
        reasons.push(format!("Pouca memória ({})", gb(hw.ram_mb)));
    } else if hw.ram_mb > 0 {
        reasons.push(format!("{} de memória", gb(hw.ram_mb)));
    }
    if hw.threads <= 2 {
        light = true;
        reasons.push(format!("Processador com {} núcleo(s)", hw.threads));
    } else {
        reasons.push(format!("Processador com {} núcleos", hw.threads));
    }

    let ram_known = hw.ram_mb > 0;
    let profile = if light {
        Profile::Light
    } else if (hw.gpu == GpuKind::Dedicated && (!ram_known || hw.ram_mb >= 8 * 1024) && hw.threads >= 4)
        || (hw.gpu == GpuKind::Integrated && hw.ram_mb >= 16 * 1024 && hw.threads >= 8)
    {
        Profile::Full
    } else {
        Profile::Balanced
    };

    Recommendation { hardware: hw, profile, reasons }
}

fn short(name: &str) -> String {
    let s: String = name.chars().take(80).collect();
    if s.is_empty() { "sem nome".into() } else { s }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hw(threads: u32, ram_gb: u64, gpu: &str) -> HardwareInfo {
        HardwareInfo {
            os: "linux".into(),
            cpu: "cpu".into(),
            threads,
            ram_mb: ram_gb * 1024,
            gpu: classify_gpu(gpu),
            gpu_name: gpu.into(),
            driver_problem: false,
        }
    }

    #[test]
    fn gpu_names() {
        assert_eq!(classify_gpu("llvmpipe (LLVM 15.0.6, 256 bits)"), GpuKind::None);
        assert_eq!(classify_gpu("Microsoft Basic Render Driver"), GpuKind::None);
        assert_eq!(classify_gpu("Google SwiftShader"), GpuKind::None);
        assert_eq!(classify_gpu("Mesa Intel(R) UHD Graphics 620 (KBL GT2)"), GpuKind::Integrated);
        assert_eq!(classify_gpu("AMD Radeon(TM) Vega 8 Graphics"), GpuKind::Integrated);
        assert_eq!(classify_gpu("NVIDIA GeForce GTX 1050 Ti/PCIe/SSE2"), GpuKind::Dedicated);
        assert_eq!(classify_gpu("AMD Radeon RX 580 Series"), GpuKind::Dedicated);
        assert_eq!(classify_gpu(""), GpuKind::Unknown);
        // Nomes como o WebView2 do Windows informa.
        assert_eq!(classify_gpu("ANGLE (Intel, Intel(R) UHD Graphics 620 Direct3D11 vs_5_0 ps_5_0, D3D11)"), GpuKind::Integrated);
        assert_eq!(classify_gpu("ANGLE (NVIDIA, NVIDIA GeForce GTX 1650 Direct3D11 vs_5_0 ps_5_0, D3D11)"), GpuKind::Dedicated);
        assert_eq!(classify_gpu("ANGLE (Google, Vulkan 1.3.0 (SwiftShader Device (Subzero)), SwiftShader driver)"), GpuKind::None);
    }

    #[test]
    fn profiles() {
        assert_eq!(recommend(hw(4, 8, "llvmpipe")).profile, Profile::Light);
        assert_eq!(recommend(hw(2, 4, "Intel HD Graphics 4000")).profile, Profile::Light);
        assert_eq!(recommend(hw(4, 3, "Intel HD Graphics 4000")).profile, Profile::Light);
        assert_eq!(recommend(hw(4, 8, "Intel UHD Graphics 620")).profile, Profile::Balanced);
        assert_eq!(recommend(hw(12, 16, "Intel Iris Xe")).profile, Profile::Full);
        assert_eq!(recommend(hw(8, 16, "NVIDIA GeForce RTX 3060")).profile, Profile::Full);
        assert_eq!(recommend(hw(4, 8, "")).profile, Profile::Balanced);
    }

    #[test]
    fn light_turns_off_heavy_things() {
        let p = PerfSettings::for_profile(Profile::Light);
        assert!(!p.transitions && !p.video_backgrounds && !p.live_thumbnails);
        assert_eq!(p.max_cameras, 1);
    }

    #[test]
    fn save_and_load() {
        let db = Db::open_in_memory().unwrap();
        assert!(PerfSettings::load(&db).unwrap().is_none());
        let mut p = PerfSettings::for_profile(Profile::Light);
        p.transitions = true;
        p.profile = Profile::Custom;
        p.save(&db).unwrap();
        assert_eq!(PerfSettings::load(&db).unwrap(), Some(p));
    }

    #[test]
    fn old_settings_fill_new_fields() {
        // Um JSON antigo, sem os campos novos, ainda carrega.
        let p: PerfSettings = serde_json::from_str(r#"{"profile":"light","transitions":false}"#).unwrap();
        assert_eq!(p.profile, Profile::Light);
        assert!(!p.transitions);
    }
}
