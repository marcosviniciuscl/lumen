//! Espelho do telão: uma cópia pequena do que ele acabou de desenhar, para a prévia da janela do
//! operador (como no OBS). Assim a janela não decodifica o vídeo e as câmeras de novo.
//!
//! A cópia é desenhada pela placa de vídeo com as mesmas camadas do quadro e lida sem esperar: o
//! telão nunca para por causa dela. Sem mudança no telão, não há cópia nova.
//!
//! Em tamanho grande ([`Mirror::sized`]), é a própria tela de um celular, que não tem janela.

use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::gpu::{Compositor, Draw, Gpu};

/// Tamanho da cópia (o monitor da janela tem uns 600 px de largura).
pub const MIRROR_W: u32 = 640;
pub const MIRROR_H: u32 = 360;

const FREE: u8 = 0;
const READING: u8 = 1;
const READY: u8 = 2;
const FAILED: u8 = 3;

pub struct Mirror {
    gpu: Arc<Gpu>,
    comp: Compositor,
    tex: wgpu::Texture,
    buf: wgpu::Buffer,
    size: (u32, u32),
    /// Em que ponto está a leitura do `buf`.
    step: Arc<AtomicU8>,
    every: Duration,
    last: Option<Instant>,
    /// O telão mudou e a cópia ainda não.
    stale: bool,
}

impl Mirror {
    pub fn new(gpu: Arc<Gpu>, fps: u8) -> Self {
        Self::sized(gpu, MIRROR_W, MIRROR_H, fps)
    }

    /// Cópia de `w` × `h`. A placa quer a linha (4 bytes por ponto) múltipla de 256: `w`, de 64.
    pub fn sized(gpu: Arc<Gpu>, w: u32, h: u32, fps: u8) -> Self {
        assert!(w.is_multiple_of(64), "largura {w}");
        let tex = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("espelho"),
            size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let buf = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("espelho"),
            size: (w * 4 * h) as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        Self {
            comp: Compositor::new(gpu.clone()),
            gpu,
            tex,
            buf,
            size: (w, h),
            step: Arc::new(AtomicU8::new(FREE)),
            every: Self::period(fps),
            last: None,
            stale: false,
        }
    }

    fn period(fps: u8) -> Duration {
        Duration::from_secs_f64(1.0 / fps.max(1) as f64)
    }

    pub fn set_fps(&mut self, fps: u8) {
        self.every = Self::period(fps);
    }

    /// O telão desenhou estas camadas: copia, se já deu a hora.
    pub fn drew(&mut self, draws: &[Draw], now: Instant) {
        self.stale = true;
        if self.step.load(Ordering::Acquire) != FREE || self.last.is_some_and(|t| now < t + self.every) {
            return;
        }
        self.stale = false;
        self.last = Some(now);
        let (w, h) = self.size;
        self.comp.render(&self.tex.create_view(&Default::default()), wgpu::TextureFormat::Rgba8Unorm, w, h, draws);
        let mut enc = self.gpu.device.create_command_encoder(&Default::default());
        enc.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo { texture: &self.tex, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
            wgpu::TexelCopyBufferInfo {
                buffer: &self.buf,
                layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w * 4), rows_per_image: Some(h) },
            },
            wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        );
        self.gpu.queue.submit([enc.finish()]);
        self.step.store(READING, Ordering::Release);
        let step = self.step.clone();
        self.buf.slice(..).map_async(wgpu::MapMode::Read, move |r| step.store(if r.is_ok() { READY } else { FAILED }, Ordering::Release));
    }

    /// A cópia que ficou pronta (RGBA), sem esperar.
    pub fn take(&mut self) -> Option<Vec<u8>> {
        if self.step.load(Ordering::Acquire) == READING {
            let _ = self.gpu.device.poll(wgpu::PollType::Poll);
        }
        match self.step.load(Ordering::Acquire) {
            READY => {
                let out = self.buf.slice(..).get_mapped_range().ok().map(|d| d.to_vec());
                self.buf.unmap();
                self.step.store(FREE, Ordering::Release);
                out
            }
            FAILED => {
                self.step.store(FREE, Ordering::Release);
                None
            }
            _ => None,
        }
    }

    /// Quando olhar de novo: a leitura em andamento, ou a mudança que ainda não foi copiada.
    pub fn due(&self, now: Instant) -> Option<Duration> {
        if self.reading() {
            return Some(Duration::from_millis(4));
        }
        self.stale.then(|| self.last.map_or(Duration::ZERO, |t| (t + self.every).saturating_duration_since(now)))
    }

    pub fn reading(&self) -> bool {
        self.step.load(Ordering::Acquire) != FREE
    }

    /// Falta copiar o último quadro e já deu a hora: o telão precisa desenhar de novo.
    pub fn wants_draw(&self, now: Instant) -> bool {
        self.stale && !self.reading() && self.last.is_none_or(|t| now >= t + self.every)
    }
}
