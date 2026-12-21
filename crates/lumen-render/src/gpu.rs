//! Compositor na placa de vídeo (wgpu): empilha as camadas do telão.
//!
//! Cada camada é um retângulo no quadro 1920×1080 preenchido com uma
//! textura (foto, vídeo, câmera ou uma camada desenhada na CPU), uma cor ou
//! um degradê, com opacidade (para as transições). O quadro é encaixado na
//! janela mantendo 16:9, com faixas pretas se a tela tiver outra proporção.
//!
//! As cores são misturadas como no navegador (sem conversão para linear):
//! texturas e tela usam formatos sem sRGB.

use std::sync::Arc;

use anyhow::{anyhow, Result};

use crate::{H, W};

/// Placa de vídeo compartilhada por todos os telões.
pub struct Gpu {
    pub instance: wgpu::Instance,
    pub adapter: wgpu::Adapter,
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    layout_u: wgpu::BindGroupLayout,
    layout_t: wgpu::BindGroupLayout,
    shader: wgpu::ShaderModule,
    sampler: wgpu::Sampler,
    pipelines: std::sync::Mutex<Vec<(wgpu::TextureFormat, Arc<wgpu::RenderPipeline>)>>,
}

const SHADER: &str = r#"
struct U { rect: vec4f, uv: vec4f, c0: vec4f, c1: vec4f, p: vec4f, g: vec4f };
@group(0) @binding(0) var<uniform> u: U;
@group(1) @binding(0) var t: texture_2d<f32>;
@group(1) @binding(1) var smp: sampler;

struct VO { @builtin(position) pos: vec4f, @location(0) uv: vec2f, @location(1) local: vec2f };

@vertex fn vs(@builtin(vertex_index) i: u32) -> VO {
  let x = f32(i & 1u);
  let y = f32((i >> 1u) & 1u);
  var o: VO;
  o.pos = vec4f(mix(u.rect.x, u.rect.z, x), mix(u.rect.y, u.rect.w, y), 0.0, 1.0);
  o.uv = vec2f(mix(u.uv.x, u.uv.z, x), mix(u.uv.y, u.uv.w, y));
  o.local = vec2f(x, y);
  return o;
}

@fragment fn fs(v: VO) -> @location(0) vec4f {
  let op = u.p.y;
  var tc = textureSample(t, smp, v.uv);
  if (u.p.x < 0.5) {
    if (u.p.z > 0.5) { tc = vec4f(tc.rgb, 1.0); }
    return tc * op;
  }
  var col = u.c0;
  if (u.p.x > 1.5) {
    let dir = vec2f(sin(u.p.w), -cos(u.p.w));
    let px = (v.local - vec2f(0.5)) * u.g.xy;
    let half = max((u.g.x * abs(dir.x) + u.g.y * abs(dir.y)) / 2.0, 0.001);
    let k = clamp((dot(px, dir) + half) / (2.0 * half), 0.0, 1.0);
    col = mix(u.c0, u.c1, k);
  }
  return vec4f(col.rgb * col.a, col.a) * op;
}
"#;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Uniform {
    rect: [f32; 4],
    uv: [f32; 4],
    c0: [f32; 4],
    c1: [f32; 4],
    p: [f32; 4],
    g: [f32; 4],
}

/// Espaço de cada camada no buffer (alinhamento exigido pelo wgpu).
const SLOT: u64 = 256;

impl Gpu {
    /// Abre a placa de vídeo. `surface` (se houver) garante que ela consegue
    /// desenhar naquela janela.
    pub fn new(instance: wgpu::Instance, surface: Option<&wgpu::Surface<'_>>) -> Result<Self> {
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            force_fallback_adapter: false,
            compatible_surface: surface,
            apply_limit_buckets: false,
        }))
        .map_err(|e| anyhow!("nenhuma placa de vídeo compatível: {e}"))?;
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("lumen"),
            required_limits: wgpu::Limits::downlevel_defaults().using_resolution(adapter.limits()),
            ..Default::default()
        }))
        .map_err(|e| anyhow!("placa de vídeo recusou: {e}"))?;
        let layout_u = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("camada"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: true,
                    min_binding_size: wgpu::BufferSize::new(std::mem::size_of::<Uniform>() as u64),
                },
                count: None,
            }],
        });
        let layout_t = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("textura"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("compositor"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("linear"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            ..Default::default()
        });
        Ok(Self { instance, adapter, device, queue, layout_u, layout_t, shader, sampler, pipelines: Default::default() })
    }

    /// Nome da placa (para o diagnóstico).
    pub fn name(&self) -> String {
        let i = self.adapter.get_info();
        format!("{} ({:?})", i.name, i.backend)
    }

    fn pipeline(&self, format: wgpu::TextureFormat) -> Arc<wgpu::RenderPipeline> {
        let mut list = self.pipelines.lock().unwrap();
        if let Some((_, p)) = list.iter().find(|(f, _)| *f == format) {
            return p.clone();
        }
        let layout = self.device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("compositor"),
            bind_group_layouts: &[Some(&self.layout_u), Some(&self.layout_t)],
            immediate_size: 0,
        });
        let blend = wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::One,
            dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
            operation: wgpu::BlendOperation::Add,
        };
        let p = Arc::new(self.device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("compositor"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &self.shader,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState { topology: wgpu::PrimitiveTopology::TriangleStrip, ..Default::default() },
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &self.shader,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState { color: blend, alpha: blend }),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        }));
        list.push((format, p.clone()));
        p
    }
}

/// Uma textura na placa de vídeo (RGBA, 8 bits).
pub struct Tex {
    tex: wgpu::Texture,
    bind: wgpu::BindGroup,
    pub w: u32,
    pub h: u32,
}

impl Tex {
    pub fn new(gpu: &Gpu, w: u32, h: u32) -> Self {
        let tex = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("camada"),
            size: wgpu::Extent3d { width: w.max(1), height: h.max(1), depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let view = tex.create_view(&Default::default());
        let bind = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("camada"),
            layout: &gpu.layout_t,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&view) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&gpu.sampler) },
            ],
        });
        Self { tex, bind, w: w.max(1), h: h.max(1) }
    }

    /// Envia os pixels (RGBA; `stride` bytes por linha).
    pub fn upload(&self, gpu: &Gpu, data: &[u8], stride: usize) {
        gpu.queue.write_texture(
            wgpu::TexelCopyTextureInfo { texture: &self.tex, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
            data,
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(stride as u32), rows_per_image: Some(self.h) },
            wgpu::Extent3d { width: self.w, height: self.h, depth_or_array_layers: 1 },
        );
    }

    /// Textura nova já com os pixels.
    pub fn from_rgba(gpu: &Gpu, w: u32, h: u32, data: &[u8]) -> Self {
        let t = Self::new(gpu, w, h);
        t.upload(gpu, data, w as usize * 4);
        t
    }
}

/// Como preencher a camada.
#[derive(Clone)]
pub enum Fill {
    /// Textura (pré-multiplicada). `opaque` ignora o alfa (quadros de vídeo).
    Tex { tex: Arc<Tex>, uv: [f32; 4], opaque: bool },
    Solid([u8; 4]),
    /// Degradê linear com ângulo do CSS (graus).
    Gradient { from: [u8; 4], to: [u8; 4], deg: f32 },
}

/// Uma camada: retângulo no quadro 1920×1080.
#[derive(Clone)]
pub struct Draw {
    pub rect: [f32; 4],
    pub fill: Fill,
    pub opacity: f32,
}

impl Draw {
    pub fn full(fill: Fill, opacity: f32) -> Self {
        Self { rect: [0.0, 0.0, W as f32, H as f32], fill, opacity }
    }
    /// Uma textura inteira cobrindo o quadro (camadas desenhadas na CPU).
    pub fn layer(tex: Arc<Tex>, opacity: f32) -> Self {
        Self::full(Fill::Tex { tex, uv: [0.0, 0.0, 1.0, 1.0], opaque: false }, opacity)
    }
}

/// Encaixa uma imagem `iw`×`ih` no retângulo `r` (x, y, w, h): `cover`
/// corta as sobras, senão cabe inteira (`contain`). Devolve (retângulo, uv).
pub fn fit(r: [f32; 4], iw: u32, ih: u32, cover: bool) -> ([f32; 4], [f32; 4]) {
    let [x, y, w, h] = r;
    let (iw, ih) = (iw.max(1) as f32, ih.max(1) as f32);
    let k = if cover { (w / iw).max(h / ih) } else { (w / iw).min(h / ih) };
    let (dw, dh) = (iw * k, ih * k);
    if cover {
        // Mesmo retângulo, recortando a textura no centro.
        let (u, v) = ((dw - w) / 2.0 / dw, (dh - h) / 2.0 / dh);
        ([x, y, w, h], [u, v, 1.0 - u, 1.0 - v])
    } else {
        ([x + (w - dw) / 2.0, y + (h - dh) / 2.0, dw, dh], [0.0, 0.0, 1.0, 1.0])
    }
}

fn straight(c: [u8; 4]) -> [f32; 4] {
    [c[0] as f32 / 255.0, c[1] as f32 / 255.0, c[2] as f32 / 255.0, c[3] as f32 / 255.0]
}

/// Desenha as camadas de um telão.
pub struct Compositor {
    gpu: Arc<Gpu>,
    ubuf: wgpu::Buffer,
    ubind: wgpu::BindGroup,
    cap: u64,
    blank: Tex,
}

impl Compositor {
    pub fn new(gpu: Arc<Gpu>) -> Self {
        let cap = 64;
        let (ubuf, ubind) = Self::alloc(&gpu, cap);
        let blank = Tex::from_rgba(&gpu, 1, 1, &[0, 0, 0, 0]);
        Self { gpu, ubuf, ubind, cap, blank }
    }

    fn alloc(gpu: &Gpu, cap: u64) -> (wgpu::Buffer, wgpu::BindGroup) {
        let ubuf = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("camadas"),
            size: cap * SLOT,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let ubind = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("camadas"),
            layout: &gpu.layout_u,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer: &ubuf,
                    offset: 0,
                    size: wgpu::BufferSize::new(std::mem::size_of::<Uniform>() as u64),
                }),
            }],
        });
        (ubuf, ubind)
    }

    pub fn gpu(&self) -> &Arc<Gpu> {
        &self.gpu
    }

    /// Desenha `draws` (de baixo para cima) em `target` (`tw`×`th` pixels).
    pub fn render(&mut self, target: &wgpu::TextureView, format: wgpu::TextureFormat, tw: u32, th: u32, draws: &[Draw]) {
        let gpu = self.gpu.clone();
        if draws.len() as u64 > self.cap {
            self.cap = (draws.len() as u64).next_power_of_two();
            (self.ubuf, self.ubind) = Self::alloc(&gpu, self.cap);
        }
        let (tw_f, th_f) = (tw.max(1) as f32, th.max(1) as f32);
        let s = (tw_f / W as f32).min(th_f / H as f32);
        let (ox, oy) = ((tw_f - W as f32 * s) / 2.0, (th_f - H as f32 * s) / 2.0);
        let clip = |x: f32, y: f32| [(ox + x * s) / tw_f * 2.0 - 1.0, 1.0 - (oy + y * s) / th_f * 2.0];
        let mut bytes = vec![0u8; draws.len() * SLOT as usize];
        for (i, d) in draws.iter().enumerate() {
            let [x, y, w, h] = d.rect;
            let a = clip(x, y);
            let b = clip(x + w, y + h);
            let mut u = Uniform { rect: [a[0], a[1], b[0], b[1]], uv: [0.0, 0.0, 1.0, 1.0], c0: [0.0; 4], c1: [0.0; 4], p: [0.0; 4], g: [w, h, 0.0, 0.0] };
            match &d.fill {
                Fill::Tex { uv, opaque, .. } => {
                    u.uv = *uv;
                    u.p = [0.0, d.opacity, if *opaque { 1.0 } else { 0.0 }, 0.0];
                }
                Fill::Solid(c) => {
                    u.c0 = straight(*c);
                    u.p = [1.0, d.opacity, 0.0, 0.0];
                }
                Fill::Gradient { from, to, deg } => {
                    u.c0 = straight(*from);
                    u.c1 = straight(*to);
                    u.p = [2.0, d.opacity, 0.0, deg.to_radians()];
                }
            }
            let at = i * SLOT as usize;
            bytes[at..at + std::mem::size_of::<Uniform>()].copy_from_slice(bytemuck::bytes_of(&u));
        }
        if !bytes.is_empty() {
            gpu.queue.write_buffer(&self.ubuf, 0, &bytes);
        }
        let pipeline = gpu.pipeline(format);
        let mut enc = gpu.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("telão") });
        {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("telão"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&pipeline);
            for (i, d) in draws.iter().enumerate() {
                if d.opacity <= 0.001 {
                    continue;
                }
                pass.set_bind_group(0, &self.ubind, &[(i as u64 * SLOT) as u32]);
                let tex = match &d.fill {
                    Fill::Tex { tex, .. } => &tex.bind,
                    _ => &self.blank.bind,
                };
                pass.set_bind_group(1, tex, &[]);
                pass.draw(0..4, 0..1);
            }
        }
        gpu.queue.submit([enc.finish()]);
    }

    /// Desenha numa textura fora da tela e devolve os pixels RGBA (testes e
    /// miniaturas).
    pub fn render_to_rgba(&mut self, tw: u32, th: u32, draws: &[Draw]) -> Vec<u8> {
        let gpu = self.gpu.clone();
        let format = wgpu::TextureFormat::Rgba8Unorm;
        let tex = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("fora da tela"),
            size: wgpu::Extent3d { width: tw, height: th, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        self.render(&tex.create_view(&Default::default()), format, tw, th, draws);
        let row = (tw * 4).div_ceil(256) * 256;
        let buf = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("leitura"),
            size: (row * th) as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut enc = gpu.device.create_command_encoder(&Default::default());
        enc.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo { texture: &tex, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
            wgpu::TexelCopyBufferInfo { buffer: &buf, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: Some(th) } },
            wgpu::Extent3d { width: tw, height: th, depth_or_array_layers: 1 },
        );
        gpu.queue.submit([enc.finish()]);
        let slice = buf.slice(..);
        slice.map_async(wgpu::MapMode::Read, |_| {});
        let _ = gpu.device.poll(wgpu::PollType::wait_indefinitely());
        let Ok(data) = slice.get_mapped_range() else { return vec![0; (tw * th * 4) as usize] };
        let mut out = Vec::with_capacity((tw * th * 4) as usize);
        for y in 0..th as usize {
            out.extend_from_slice(&data[y * row as usize..y * row as usize + tw as usize * 4]);
        }
        out
    }
}

