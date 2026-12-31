//! Compositor na placa de vídeo (wgpu): empilha as camadas do telão.
//!
//! Cada camada é um retângulo no quadro 1920×1080 preenchido com uma
//! textura (foto, vídeo, câmera ou uma camada desenhada na CPU), uma cor ou
//! um degradê, com opacidade (para as transições). O quadro é encaixado na
//! janela mantendo 16:9, com faixas pretas se a tela tiver outra proporção.
//!
//! As cores são misturadas como no navegador (sem conversão para linear):
//! texturas e tela usam formatos sem sRGB.
//!
//! Para as cenas, cada camada pode ter recorte com cantos arredondados, e há
//! sombra e contorno como o `box-shadow` do CSS. Imagem muito reduzida (a
//! projeção num canto) junta várias amostras por pixel, para não serrilhar.
//! Quadros de câmera chegam em YUV (os planos do JPEG) e viram RGB aqui
//! (`YuvTex`), como no OBS: o processador só decodifica.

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
    yuv: std::sync::OnceLock<(wgpu::BindGroupLayout, wgpu::RenderPipeline)>,
    /// Giro de 90°, 180° e 270° (vídeo de celular em pé).
    turns: [std::sync::OnceLock<wgpu::RenderPipeline>; 3],
}

const SHADER: &str = r#"
struct U { rect: vec4f, uv: vec4f, c0: vec4f, c1: vec4f, p: vec4f, g: vec4f, fr: vec4f, clip: vec4f, k: vec4f, e: vec4f };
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

// Distância até a borda da caixa (x0, y0, x1, y1) com cantos de raio r, em px do quadro
// (negativa dentro). `sharp`: sem raio, os cantos de fora ficam retos (como o CSS).
fn sd_box(p: vec2f, b: vec4f, r: f32, sharp: bool) -> f32 {
  let c = (b.xy + b.zw) * 0.5;
  let h = max((b.zw - b.xy) * 0.5, vec2f(0.0));
  let rr = clamp(r, 0.0, min(h.x, h.y));
  let q = abs(p - c) - h + vec2f(rr);
  if (sharp && rr < 0.01) { return max(q.x, q.y); }
  return length(max(q, vec2f(0.0))) + min(max(q.x, q.y), 0.0) - rr;
}

// Quanto do pixel fica dentro (k.w = pixels da tela por px do quadro).
fn inside(d: f32) -> f32 { return clamp(0.5 - d * u.k.w, 0.0, 1.0); }

// Abramowitz e Stegun 7.1.26.
fn erf(x: f32) -> f32 {
  let a = abs(x);
  let t = 1.0 / (1.0 + 0.3275911 * a);
  let y = 1.0 - (((((1.061405429 * t - 1.453152027) * t) + 1.421413741) * t - 0.284496736) * t + 0.254829592) * t * exp(-a * a);
  return sign(x) * y;
}

@fragment fn fs(v: VO) -> @location(0) vec4f {
  let op = u.p.y;
  let pos = u.fr.xy + v.local * u.fr.zw;
  // Pixels da textura por pixel da tela (fora do `if`: derivada só em fluxo uniforme).
  let fw = fwidth(v.uv);
  let foot = fw * vec2f(textureDimensions(t));
  let kind = u.k.y;
  var shape = 1.0;
  if (kind > 0.5 && kind < 1.5) { shape = inside(sd_box(pos, u.clip, u.k.x, false)); }
  if (u.p.x < 0.5) {
    // Reduzida mais que 1,5×: média de até 4×4 amostras dentro do pixel.
    let n = vec2i(clamp(ceil(foot / 1.5), vec2f(1.0), vec2f(4.0)));
    var acc = vec4f(0.0);
    for (var j = 0; j < n.y; j = j + 1) {
      for (var i = 0; i < n.x; i = i + 1) {
        let o = (vec2f(f32(i), f32(j)) + 0.5) / vec2f(n) - 0.5;
        acc = acc + textureSampleLevel(t, smp, v.uv + o * fw, 0.0);
      }
    }
    var tc = acc / f32(n.x * n.y);
    if (u.p.z > 0.5) { tc = vec4f(tc.rgb, 1.0); }
    // `p.w` escurece a cor, não o que é transparente (como o `brightness` do CSS).
    return vec4f(tc.rgb * (1.0 - u.p.w), tc.a) * (op * shape);
  }
  var col = u.c0;
  if (u.p.x > 1.5 && u.p.x < 2.5) {
    let dir = vec2f(sin(u.p.w), -cos(u.p.w));
    let px = (v.local - vec2f(0.5)) * u.g.xy;
    let half = max((u.g.x * abs(dir.x) + u.g.y * abs(dir.y)) / 2.0, 0.001);
    let k = clamp((dot(px, dir) + half) / (2.0 * half), 0.0, 1.0);
    col = mix(u.c0, u.c1, k);
  }
  if (u.p.x > 2.5) {
    // Degradê redondo: centro e raios em fração da caixa; a última cor em `p.z` do raio.
    let d = length((v.local - u.e.xy) / max(u.e.zw, vec2f(0.0001)));
    col = mix(u.c0, u.c1, clamp(d / max(u.p.z, 0.0001), 0.0, 1.0));
  }
  var a = col.a * shape;
  if (kind > 1.5 && kind < 2.5) {
    // Sombra: caixa desfocada (desvio k.z), só fora da caixa da camada (e).
    let d = sd_box(pos, u.clip, u.k.x, false);
    let sh = 0.5 - 0.5 * erf(d / (max(u.k.z, 0.001) * 1.41421356));
    a = col.a * sh * (1.0 - inside(sd_box(pos, u.e, u.k.x, false)));
  }
  if (kind > 2.5) {
    // Contorno de largura k.z por fora da caixa.
    let d = sd_box(pos, u.clip, u.k.x, true);
    a = col.a * clamp(inside(d - u.k.z) - inside(d), 0.0, 1.0);
  }
  return vec4f(col.rgb * a, a) * op;
}
"#;

/// Converte um quadro YUV (planos do JPEG, faixa cheia BT.601) em RGB.
const YUV_SHADER: &str = r#"
@group(0) @binding(0) var ty: texture_2d<f32>;
@group(0) @binding(1) var tu: texture_2d<f32>;
@group(0) @binding(2) var tv: texture_2d<f32>;
@group(0) @binding(3) var smp: sampler;

struct VO { @builtin(position) pos: vec4f, @location(0) uv: vec2f };

@vertex fn vs(@builtin(vertex_index) i: u32) -> VO {
  let x = f32(i & 1u);
  let y = f32((i >> 1u) & 1u);
  var o: VO;
  o.pos = vec4f(x * 2.0 - 1.0, 1.0 - y * 2.0, 0.0, 1.0);
  o.uv = vec2f(x, y);
  return o;
}

@fragment fn fs(v: VO) -> @location(0) vec4f {
  let y = textureSampleLevel(ty, smp, v.uv, 0.0).r;
  let cb = textureSampleLevel(tu, smp, v.uv, 0.0).r - 0.501961;
  let cr = textureSampleLevel(tv, smp, v.uv, 0.0).r - 0.501961;
  let rgb = vec3f(y + 1.402 * cr, y - 0.344136 * cb - 0.714136 * cr, y + 1.772 * cb);
  return vec4f(clamp(rgb, vec3f(0.0), vec3f(1.0)), 1.0);
}
"#;

/// Gira a imagem em quartos de volta, no sentido horário (`Q`).
const TURN_SHADER: &str = r#"
@group(0) @binding(0) var t: texture_2d<f32>;
@group(0) @binding(1) var smp: sampler;
override Q: u32 = 1u;

struct VO { @builtin(position) pos: vec4f, @location(0) uv: vec2f };

@vertex fn vs(@builtin(vertex_index) i: u32) -> VO {
  let x = f32(i & 1u);
  let y = f32((i >> 1u) & 1u);
  var o: VO;
  o.pos = vec4f(x * 2.0 - 1.0, 1.0 - y * 2.0, 0.0, 1.0);
  o.uv = vec2f(x, y);
  return o;
}

@fragment fn fs(v: VO) -> @location(0) vec4f {
  var uv = vec2f(v.uv.y, 1.0 - v.uv.x);
  if (Q == 2u) { uv = vec2f(1.0) - v.uv; }
  if (Q == 3u) { uv = vec2f(1.0 - v.uv.y, v.uv.x); }
  return vec4f(textureSampleLevel(t, smp, uv, 0.0).rgb, 1.0);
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
    /// Retângulo da camada em px do quadro (x, y, w, h).
    fr: [f32; 4],
    /// Caixa do recorte, da sombra ou do contorno (x0, y0, x1, y1).
    clip: [f32; 4],
    /// Raio, forma (1 recorte, 2 sombra, 3 contorno), desvio ou largura, escala da tela.
    k: [f32; 4],
    /// Sombra: caixa da camada. Degradê redondo: centro e raios.
    e: [f32; 4],
}

/// Espaço de cada camada no buffer (alinhamento exigido pelo wgpu).
const SLOT: u64 = 256;

impl Gpu {
    /// Abre a placa de vídeo. `surface` (se houver) garante que ela consegue
    /// desenhar naquela janela.
    pub fn new(instance: wgpu::Instance, surface: Option<&wgpu::Surface<'_>>) -> Result<Self> {
        Self::with(instance, surface, false)
    }

    /// `software`: o desenho feito pelo processador (lavapipe, llvmpipe, WARP), para quando a
    /// placa de vídeo não abre.
    pub fn with(instance: wgpu::Instance, surface: Option<&wgpu::Surface<'_>>, software: bool) -> Result<Self> {
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            force_fallback_adapter: software,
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
        Ok(Self { instance, adapter, device, queue, layout_u, layout_t, shader, sampler, pipelines: Default::default(), yuv: Default::default(), turns: Default::default() })
    }

    /// É o desenho feito pelo processador (sem placa de vídeo)?
    pub fn is_software(&self) -> bool {
        self.adapter.get_info().device_type == wgpu::DeviceType::Cpu
    }

    fn yuv(&self) -> &(wgpu::BindGroupLayout, wgpu::RenderPipeline) {
        self.yuv.get_or_init(|| {
            let tex = |binding| wgpu::BindGroupLayoutEntry {
                binding,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            };
            let layout = self.device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("yuv"),
                entries: &[
                    tex(0),
                    tex(1),
                    tex(2),
                    wgpu::BindGroupLayoutEntry {
                        binding: 3,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                        count: None,
                    },
                ],
            });
            let shader = self.device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("yuv"),
                source: wgpu::ShaderSource::Wgsl(YUV_SHADER.into()),
            });
            let pl = self.device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("yuv"),
                bind_group_layouts: &[Some(&layout)],
                immediate_size: 0,
            });
            let pipeline = self.device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("yuv"),
                layout: Some(&pl),
                vertex: wgpu::VertexState { module: &shader, entry_point: Some("vs"), compilation_options: Default::default(), buffers: &[] },
                primitive: wgpu::PrimitiveState { topology: wgpu::PrimitiveTopology::TriangleStrip, ..Default::default() },
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some("fs"),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: wgpu::TextureFormat::Rgba8Unorm,
                        blend: None,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            });
            (layout, pipeline)
        })
    }

    /// Converte o quadro YUV em RGB na textura `out` (do mesmo tamanho do plano Y).
    pub fn yuv_to_rgba(&self, src: &YuvTex, out: &Tex) {
        self.fill(&self.yuv().1, &src.bind, out);
    }

    /// Copia `src` girada `quarters` quartos de volta (1 a 3, sentido horário) para `out`.
    pub fn turn(&self, src: &Tex, out: &Tex, quarters: u8) {
        let q = quarters.clamp(1, 3);
        let pipeline = self.turns[q as usize - 1].get_or_init(|| {
            let shader = self.device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("giro"),
                source: wgpu::ShaderSource::Wgsl(TURN_SHADER.into()),
            });
            let layout = self.device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("giro"),
                bind_group_layouts: &[Some(&self.layout_t)],
                immediate_size: 0,
            });
            let constants = [("Q", q as f64)];
            let options = wgpu::PipelineCompilationOptions { constants: &constants, ..Default::default() };
            self.device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("giro"),
                layout: Some(&layout),
                vertex: wgpu::VertexState { module: &shader, entry_point: Some("vs"), compilation_options: options.clone(), buffers: &[] },
                primitive: wgpu::PrimitiveState { topology: wgpu::PrimitiveTopology::TriangleStrip, ..Default::default() },
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some("fs"),
                    compilation_options: options,
                    targets: &[Some(wgpu::ColorTargetState {
                        format: wgpu::TextureFormat::Rgba8Unorm,
                        blend: None,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            })
        });
        self.fill(pipeline, &src.bind, out);
    }

    /// Preenche a textura `out` inteira com um programa que lê `bind`.
    fn fill(&self, pipeline: &wgpu::RenderPipeline, bind: &wgpu::BindGroup, out: &Tex) {
        let mut enc = self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("quadro") });
        {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("quadro"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &out.view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, bind, &[]);
            pass.draw(0..4, 0..1);
        }
        self.queue.submit([enc.finish()]);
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
    view: wgpu::TextureView,
    bind: wgpu::BindGroup,
    pub w: u32,
    pub h: u32,
    /// Recebe BGRA (captura de tela, navegador) em vez de RGBA.
    pub bgra: bool,
}

impl Tex {
    pub fn new(gpu: &Gpu, w: u32, h: u32) -> Self {
        Self::with(gpu, w, h, false)
    }

    /// Para quadros em BGRA: a placa de vídeo troca as cores ao ler.
    pub fn new_bgra(gpu: &Gpu, w: u32, h: u32) -> Self {
        Self::with(gpu, w, h, true)
    }

    fn with(gpu: &Gpu, w: u32, h: u32, bgra: bool) -> Self {
        let tex = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("camada"),
            size: wgpu::Extent3d { width: w.max(1), height: h.max(1), depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: if bgra { wgpu::TextureFormat::Bgra8Unorm } else { wgpu::TextureFormat::Rgba8Unorm },
            // Também é alvo: a projeção dentro da cena e o quadro da câmera convertido.
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::RENDER_ATTACHMENT,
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
        Self { tex, view, bind, w: w.max(1), h: h.max(1), bgra }
    }

    /// Envia os pixels (RGBA, ou BGRA se for `bgra`; `stride` bytes por linha).
    pub fn upload(&self, gpu: &Gpu, data: &[u8], stride: usize) {
        gpu.queue.write_texture(
            wgpu::TexelCopyTextureInfo { texture: &self.tex, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
            data,
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(stride as u32), rows_per_image: Some(self.h) },
            wgpu::Extent3d { width: self.w, height: self.h, depth_or_array_layers: 1 },
        );
    }

    /// Para desenhar nela.
    pub fn view(&self) -> &wgpu::TextureView {
        &self.view
    }

    /// Textura nova já com os pixels.
    pub fn from_rgba(gpu: &Gpu, w: u32, h: u32, data: &[u8]) -> Self {
        let t = Self::new(gpu, w, h);
        t.upload(gpu, data, w as usize * 4);
        t
    }
}

/// Um plano do quadro (Y, Cb ou Cr): `stride` bytes por linha.
pub struct Plane<'a> {
    pub w: u32,
    pub h: u32,
    pub stride: usize,
    pub data: &'a [u8],
}

/// Quadro de câmera em YUV na placa de vídeo: três texturas de um canal.
pub struct YuvTex {
    planes: Vec<wgpu::Texture>,
    sizes: [(u32, u32); 3],
    bind: wgpu::BindGroup,
}

impl YuvTex {
    pub fn new(gpu: &Gpu, sizes: [(u32, u32); 3]) -> Self {
        let planes: Vec<wgpu::Texture> = sizes
            .iter()
            .map(|&(w, h)| {
                gpu.device.create_texture(&wgpu::TextureDescriptor {
                    label: Some("câmera"),
                    size: wgpu::Extent3d { width: w.max(1), height: h.max(1), depth_or_array_layers: 1 },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: wgpu::TextureFormat::R8Unorm,
                    usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                    view_formats: &[],
                    texture_binding_view_dimension: None,
                })
            })
            .collect();
        let views: Vec<wgpu::TextureView> = planes.iter().map(|t| t.create_view(&Default::default())).collect();
        let bind = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("câmera"),
            layout: &gpu.yuv().0,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&views[0]) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&views[1]) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&views[2]) },
                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::Sampler(&gpu.sampler) },
            ],
        });
        Self { planes, sizes, bind }
    }

    pub fn sizes(&self) -> [(u32, u32); 3] {
        self.sizes
    }

    pub fn upload(&self, gpu: &Gpu, planes: &[Plane<'_>; 3]) {
        for (t, p) in self.planes.iter().zip(planes) {
            gpu.queue.write_texture(
                wgpu::TexelCopyTextureInfo { texture: t, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
                p.data,
                wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(p.stride as u32), rows_per_image: Some(p.h) },
                wgpu::Extent3d { width: p.w.max(1), height: p.h.max(1), depth_or_array_layers: 1 },
            );
        }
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
    /// Degradê redondo do CSS: centro e raios em fração da caixa; `to` chega em `stop` do raio.
    Radial { from: [u8; 4], to: [u8; 4], center: [f32; 2], radii: [f32; 2], stop: f32 },
    /// Sombra do `box-shadow` (só por fora de `element`): `shadow` é a caixa deslocada.
    Shadow { color: [u8; 4], shadow: [f32; 4], element: [f32; 4], radius: f32, blur: f32 },
    /// Contorno do `box-shadow` com espalhamento (`0 0 0 Npx`), por fora de `element`.
    Ring { color: [u8; 4], element: [f32; 4], radius: f32, width: f32 },
}

/// Recorte de uma camada: só aparece dentro da caixa (x, y, w, h), com cantos de raio `radius`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Clip {
    pub rect: [f32; 4],
    pub radius: f32,
}

/// Uma camada: retângulo no quadro 1920×1080.
#[derive(Clone)]
pub struct Draw {
    pub rect: [f32; 4],
    pub fill: Fill,
    pub opacity: f32,
    pub clip: Option<Clip>,
    /// Quanto escurece a textura (0 a 1).
    pub dim: f32,
}

impl Draw {
    pub fn at(rect: [f32; 4], fill: Fill, opacity: f32) -> Self {
        Self { rect, fill, opacity, clip: None, dim: 0.0 }
    }
    pub fn full(fill: Fill, opacity: f32) -> Self {
        Self::at([0.0, 0.0, W as f32, H as f32], fill, opacity)
    }
    pub fn clipped(mut self, clip: Option<Clip>) -> Self {
        self.clip = clip;
        self
    }
    pub fn dimmed(mut self, dim: f32) -> Self {
        self.dim = dim;
        self
    }
    /// Sombra de `element` deslocada `dy` para baixo e desfocada `blur` (como o CSS).
    pub fn shadow(element: [f32; 4], radius: f32, dy: f32, blur: f32, color: [u8; 4], opacity: f32) -> Self {
        let [x, y, w, h] = element;
        let pad = blur * 1.5 + 2.0;
        let shadow = [x, y + dy, w, h];
        Self::at([x - pad, y + dy - pad, w + pad * 2.0, h + pad * 2.0], Fill::Shadow { color, shadow, element, radius, blur }, opacity)
    }
    /// Contorno de largura `width` por fora de `element`.
    pub fn ring(element: [f32; 4], radius: f32, width: f32, color: [u8; 4], opacity: f32) -> Self {
        let [x, y, w, h] = element;
        let pad = width + 2.0;
        Self::at([x - pad, y - pad, w + pad * 2.0, h + pad * 2.0], Fill::Ring { color, element, radius, width }, opacity)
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

/// (x, y, w, h) → (x0, y0, x1, y1).
fn corners(r: [f32; 4]) -> [f32; 4] {
    [r[0], r[1], r[0] + r[2], r[1] + r[3]]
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
            let mut u = Uniform {
                rect: [a[0], a[1], b[0], b[1]],
                uv: [0.0, 0.0, 1.0, 1.0],
                c0: [0.0; 4],
                c1: [0.0; 4],
                p: [0.0; 4],
                g: [w, h, 0.0, 0.0],
                fr: d.rect,
                clip: [0.0; 4],
                k: [0.0, 0.0, 0.0, s],
                e: [0.0; 4],
            };
            if let Some(c) = d.clip {
                u.clip = corners(c.rect);
                u.k[0] = c.radius;
                u.k[1] = 1.0;
            }
            match &d.fill {
                Fill::Tex { uv, opaque, .. } => {
                    u.uv = *uv;
                    u.p = [0.0, d.opacity, if *opaque { 1.0 } else { 0.0 }, d.dim];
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
                Fill::Radial { from, to, center, radii, stop } => {
                    u.c0 = straight(*from);
                    u.c1 = straight(*to);
                    u.p = [3.0, d.opacity, *stop, 0.0];
                    u.e = [center[0], center[1], radii[0], radii[1]];
                }
                Fill::Shadow { color, shadow, element, radius, blur } => {
                    u.c0 = straight(*color);
                    u.p = [1.0, d.opacity, 0.0, 0.0];
                    u.clip = corners(*shadow);
                    u.e = corners(*element);
                    u.k = [*radius, 2.0, blur / 2.0, s];
                }
                Fill::Ring { color, element, radius, width } => {
                    u.c0 = straight(*color);
                    u.p = [1.0, d.opacity, 0.0, 0.0];
                    u.clip = corners(*element);
                    u.k = [*radius, 3.0, *width, s];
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

    /// Desenha `draws` numa textura (a projeção dentro de uma cena).
    pub fn render_tex(&mut self, out: &Tex, draws: &[Draw]) {
        self.render(&out.view, wgpu::TextureFormat::Rgba8Unorm, out.w, out.h, draws);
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

