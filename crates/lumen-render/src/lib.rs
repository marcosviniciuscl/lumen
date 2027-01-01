//! Renderizador nativo dos telões (prancha 12): wgpu desenha as camadas e a
//! libmpv toca os vídeos. Usado nas telas HDMI; as telas pela rede (TV,
//! navegador) continuam com a interface web.

pub mod gpu;
pub mod mirror;
pub mod mpv;
pub mod output;
pub mod paint;
pub mod computer;
pub mod route;
pub mod sound;
pub mod text;
/// O som dos programas no Windows (fora dele, só os testes das contas).
#[cfg(any(windows, test))]
pub mod wasapi;

pub use gpu::Gpu;
pub use output::{CameraOpener, Frame, FrameSource, Output, Settings, Wake};

/// Quadro virtual do telão: tudo é medido nele e escalado para a tela.
pub const W: u32 = 1920;
pub const H: u32 = 1080;

/// Abre o wgpu (Vulkan, DirectX 12 ou Metal).
pub fn instance() -> wgpu::Instance {
    instance_with(None)
}

/// Instância só com a API gráfica escolhida (`None` = a melhor da placa).
/// `WGPU_BACKEND` no ambiente ainda ganha.
pub fn instance_with(backends: Option<wgpu::Backends>) -> wgpu::Instance {
    let mut desc = wgpu::InstanceDescriptor::new_without_display_handle_from_env();
    desc.backends = backends.unwrap_or(wgpu::Backends::PRIMARY).with_env();
    // Sem as camadas de validação do driver no desenvolvimento: deixam cada quadro bem mais lento.
    // `WGPU_VALIDATION=1` liga de volta.
    desc.flags = wgpu::InstanceFlags::empty().with_env();
    wgpu::Instance::new(desc)
}
pub use anyhow;
pub use wgpu;
