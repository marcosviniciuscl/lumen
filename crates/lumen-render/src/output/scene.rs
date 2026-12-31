//! Cenas no telão nativo: as camadas da cena no ar, iguais ao `SceneRender.svelte`
//! (as mesmas medidas no quadro 1920×1080). Mudou o visual de um, mude o outro.
//!
//! - A camada "Projeção" é a projeção inteira (`Output::projection`), desenhada numa
//!   textura do tamanho da tela e encaixada na caixa (cheia, inteira ou no tamanho
//!   original, como `projWidth`).
//! - Câmeras, fundo e projeção vão direto na placa de vídeo; legenda, nome, logo e a
//!   câmera desligada são desenhados na CPU do tamanho da caixa (mudam pouco).
//! - Cada camada tem recorte com cantos arredondados, sombra e contorno (o
//!   `box-shadow` da interface) e animação de entrada ao trocar de cena.
//! - A cena nova entra por cima da anterior com fade (`Bus::last_ms`), como o
//!   `LiveOutput.svelte`. Ao abrir o telão, a cena aparece sem animação.
//! - Tela preta: nada. Logo (F3) e papel de parede (F2): a projeção toma o telão inteiro.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::Instant;

use lumen_core::model::{Camera, LiveState, OutputMode};
use lumen_core::scenes::{photo_rect, Bus, Enter, Fit, Layer as SceneLayer, LayerKind, Leave, Strength};

use super::{sooner, Output, Wake};
use crate::gpu::{fit, Clip, Compositor, Draw, Fill, Tex};
use crate::paint::{hex, rgba, Canvas};
use crate::text::{Laid, Shadow, Style};
use crate::{H, W};

/// Uma cena na tela: a do ar e, durante a troca, a anterior por baixo.
struct Shown {
    id: String,
    born: Instant,
    /// Duração do fade de entrada (0 = corte seco).
    ms: u32,
    /// As camadas animam a entrada (não na primeira cena, ao abrir o telão).
    enter: bool,
}

#[derive(Default)]
pub(super) struct SceneState {
    shown: Vec<Shown>,
    /// Compositor próprio da projeção (a textura da camada "Projeção").
    comp: Option<Compositor>,
    proj: Option<Arc<Tex>>,
    /// Camadas desenhadas na CPU, pelo conteúdo e tamanho.
    tex: HashMap<String, Arc<Tex>>,
}

impl SceneState {
    fn set(&mut self, id: &str, now: Instant, ms: u32) {
        if self.shown.last().is_some_and(|s| s.id == id) {
            return;
        }
        let first = self.shown.is_empty();
        let ms = if first { 0 } else { ms };
        let entry = Shown { id: id.to_string(), born: now, ms, enter: !first };
        if ms > 0 {
            let keep = self.shown.pop();
            self.shown = keep.into_iter().collect();
            self.shown.push(entry);
        } else {
            self.shown = vec![entry];
        }
    }

    /// As cenas de agora: (cena, opacidade, quando entrou, anima a entrada).
    fn items(&mut self, now: Instant) -> Vec<(String, f32, Instant, bool)> {
        if self.shown.len() > 1 && self.shown.last().is_some_and(|s| elapsed_ms(s.born, now) >= s.ms as f32) {
            let last = self.shown.pop();
            self.shown = last.into_iter().collect();
        }
        self.shown
            .iter()
            .map(|s| {
                let op = if s.ms == 0 { 1.0 } else { bezier(EASE, elapsed_ms(s.born, now) / s.ms as f32) };
                (s.id.clone(), op, s.born, s.enter)
            })
            .collect()
    }

    fn fading(&self) -> bool {
        self.shown.len() > 1
    }
}

fn elapsed_ms(t: Instant, now: Instant) -> f32 {
    now.saturating_duration_since(t).as_secs_f32() * 1000.0
}

/// `ease` do CSS (o fade entre cenas).
const EASE: [f32; 4] = [0.25, 0.1, 0.25, 1.0];
/// A animação de entrada das camadas (`cubic-bezier(.2, .7, .2, 1)`).
const ENTER: [f32; 4] = [0.2, 0.7, 0.2, 1.0];

/// `cubic-bezier(x1, y1, x2, y2)` do CSS em `t` (0 a 1).
fn bezier(c: [f32; 4], t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    let at = |a: f32, b: f32, s: f32| 3.0 * a * s * (1.0 - s) * (1.0 - s) + 3.0 * b * s * s * (1.0 - s) + s * s * s;
    let (mut lo, mut hi) = (0.0f32, 1.0f32);
    for _ in 0..24 {
        let mid = (lo + hi) / 2.0;
        if at(c[0], c[2], mid) < t {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    at(c[1], c[3], (lo + hi) / 2.0)
}

/// O bus da saída; sem ele, como a interface (`busOf`): a primeira cena no ar.
pub(super) fn bus_of(st: &LiveState, output: &str) -> Bus {
    st.buses.iter().find(|b| b.output == output).cloned().unwrap_or_else(|| {
        let first = st.scene_set.scenes.first().map(|s| s.id.clone()).unwrap_or_default();
        let preview = st.scene_set.scenes.get(1).map(|s| s.id.clone()).unwrap_or_else(|| first.clone());
        Bus { output: output.to_string(), program: first, preview, transition_ms: 500, last_ms: 0, held: None }
    })
}

/// Caixa em % do quadro → px do quadro.
fn pct(x: f32, y: f32, w: f32, h: f32) -> [f32; 4] {
    let (fw, fh) = (W as f32 / 100.0, H as f32 / 100.0);
    [x * fw, y * fh, w * fw, h * fh]
}

/// A fonte inteira, sem o corte (`sourceBox` em `scenes.ts`), em px do quadro.
fn source_box(l: &SceneLayer) -> [f32; 4] {
    let c = &l.crop;
    let w = l.w / (1.0 - (c.left + c.right) / 100.0).max(0.01);
    let h = l.h / (1.0 - (c.top + c.bottom) / 100.0).max(0.01);
    pct(l.x - w * c.left / 100.0, l.y - h * c.top / 100.0, w, h)
}

fn has_crop(l: &SceneLayer) -> bool {
    let c = &l.crop;
    c.left > 0.0 || c.top > 0.0 || c.right > 0.0 || c.bottom > 0.0
}

/// Largura da projeção dentro da caixa, conforme o enquadramento (`projWidth`).
fn proj_width(l: &SceneLayer) -> f32 {
    let s = source_box(l);
    match l.fit {
        Fit::Crop => W as f32,
        Fit::Fit => s[2].min(s[3] * 16.0 / 9.0),
        Fit::Fill => s[2].max(s[3] * 16.0 / 9.0),
    }
}

/// Projeção sozinha cobrindo o telão, sem efeito: igual à projeção sem cena.
fn plain_projection(l: &SceneLayer) -> bool {
    matches!(l.kind, LayerKind::Projection)
        && l.x.abs() < 0.01
        && l.y.abs() < 0.01
        && (l.w - 100.0).abs() < 0.01
        && (l.h - 100.0).abs() < 0.01
        && !has_crop(l)
        && l.radius == 0
        && l.border == Strength::None
        && l.shadow == Strength::None
}

/// Título da camada de câmera (`layerTitle` em `scenes.ts`).
fn layer_title(kind: &LayerKind, cameras: &[Camera]) -> String {
    match kind {
        LayerKind::Camera { source: Some(id), .. } => {
            cameras.iter().find(|c| c.id == *id).map(|c| c.name.clone()).unwrap_or_else(|| "Fonte desligada".into())
        }
        LayerKind::Camera { slot: 0, .. } => "Câmera principal".into(),
        LayerKind::Camera { slot, .. } => format!("Câmera {}", slot + 1),
        _ => String::new(),
    }
}

impl Output {
    /// As camadas da cena no ar. `proj` é a projeção de agora (quadro inteiro).
    pub(super) fn scene_draws(&mut self, st: &Arc<LiveState>, bus: &Bus, proj: Vec<Draw>, now: Instant, wake: &mut Wake) -> Vec<Draw> {
        let animate = self.set.transitions;
        self.scene.set(&bus.program, now, if animate { bus.last_ms } else { 0 });
        match st.mode {
            // Tela preta: nada, nem as câmeras.
            OutputMode::Black => return vec![],
            // Logo (F3) e só o papel de parede (F2) tomam o telão inteiro, como a tela preta.
            OutputMode::Logo | OutputMode::Background => return proj,
            _ => {}
        }
        let items = self.scene.items(now);
        if self.scene.fading() {
            sooner(Wake::Now, wake);
        }
        let st = st.clone();
        let scene_of = |id: &str| st.scene_set.scenes.iter().find(|s| s.id == id);

        // Entrada de cada camada: opacidade e deslocamento de agora.
        let enter = |l: &SceneLayer, born: Instant, anim: bool| -> (f32, f32, f32, bool) {
            if !(anim && animate) || l.enter == Enter::None {
                return (1.0, 0.0, 0.0, false);
            }
            let t = elapsed_ms(born, now) / l.enter_ms.max(1) as f32;
            let e = bezier(ENTER, t);
            let (dx, dy) = match l.enter {
                Enter::SlideLeft => (-60.0 * (1.0 - e), 0.0),
                Enter::SlideUp => (0.0, 60.0 * (1.0 - e)),
                _ => (0.0, 0.0),
            };
            (e, dx, dy, t < 1.0)
        };

        // "Só projeção" sem animação: a projeção direto, sem passar por uma textura.
        if let [(id, op, born, anim)] = items.as_slice() {
            if let Some(sc) = scene_of(id) {
                let vis: Vec<&SceneLayer> = sc.layers.iter().filter(|l| l.visible).collect();
                if let [l] = vis.as_slice() {
                    if plain_projection(l) && *op >= 1.0 && !enter(l, *born, *anim).3 {
                        self.scene.tex.clear();
                        return proj;
                    }
                }
            }
        }

        let needs_proj = items
            .iter()
            .any(|(id, ..)| scene_of(id).is_some_and(|sc| sc.layers.iter().any(|l| l.visible && matches!(l.kind, LayerKind::Projection))));
        let proj_tex = needs_proj.then(|| self.render_projection(&proj));

        let mut out = vec![];
        let mut used = HashSet::new();
        for (id, op, born, anim) in &items {
            let Some(sc) = scene_of(id) else { continue };
            for l in sc.layers.iter().filter(|l| l.visible) {
                let (e, dx, dy, moving) = enter(l, *born, *anim);
                if moving {
                    sooner(Wake::Now, wake);
                }
                self.scene_layer(&st, l, op * e, (dx, dy), proj_tex.as_ref(), &mut out, &mut used);
            }
        }
        self.scene.tex.retain(|k, _| used.contains(k));
        out
    }

    /// Imagens das cenas que podem aparecer (a do ar, a da prévia e as das automações
    /// desta saída): já ficam carregadas, para a troca não mostrar o fundo vazio.
    pub(super) fn scene_photos(&mut self, st: &LiveState, used: &mut HashSet<String>) {
        let id = self.set.cfg.id.clone();
        let bus = bus_of(st, &id);
        let max = super::phys_cover(self.phys());
        let soon = |s: &lumen_core::scenes::SceneDef| s.id == bus.program || s.id == bus.preview || st.scene_set.rules.iter().any(|r| {
                r.output == id && (r.enter.as_ref() == Some(&s.id) || matches!(&r.leave, Leave::Scene { id } if *id == s.id))
            });
        for l in st.scene_set.scenes.iter().filter(|s| soon(s)).flat_map(|s| &s.layers) {
            if let LayerKind::Photo { file, turn, .. } = &l.kind {
                let path = self.set.media_dir.join(file);
                if used.insert(super::Images::key(&path, *turn)) {
                    self.images.get_turned(&path, max, *turn);
                }
            }
        }
    }

    /// Desenha a projeção numa textura do tamanho da tela.
    fn render_projection(&mut self, draws: &[Draw]) -> Arc<Tex> {
        let (pw, ph) = self.phys();
        let gpu = self.comp.gpu().clone();
        let tex = match &self.scene.proj {
            Some(t) if t.w == pw && t.h == ph => t.clone(),
            _ => Arc::new(Tex::new(&gpu, pw, ph)),
        };
        self.scene.proj = Some(tex.clone());
        self.scene.comp.get_or_insert_with(|| Compositor::new(gpu)).render_tex(&tex, draws);
        tex
    }

    /// Uma camada da cena (com a sombra e o contorno dela).
    #[allow(clippy::too_many_arguments)]
    fn scene_layer(
        &mut self,
        st: &LiveState,
        l: &SceneLayer,
        op: f32,
        (dx, dy): (f32, f32),
        proj: Option<&Arc<Tex>>,
        out: &mut Vec<Draw>,
        used: &mut HashSet<String>,
    ) {
        let mv = |r: [f32; 4]| [r[0] + dx, r[1] + dy, r[2], r[3]];
        let b = mv(pct(l.x, l.y, l.w, l.h));
        let src = mv(source_box(l));
        let radius = l.radius as f32;
        // `overflow: hidden`, menos no nome e na legenda (só com corte).
        let clips = has_crop(l) || !matches!(l.kind, LayerKind::Name | LayerKind::Caption);
        let clip = clips.then_some(Clip { rect: b, radius });
        // `box-shadow`: o contorno por cima da sombra, os dois embaixo da camada.
        match l.shadow {
            Strength::Soft => out.push(Draw::shadow(b, radius, 12.0, 40.0, rgba(0, 0, 0, 0.45), op)),
            Strength::Strong => out.push(Draw::shadow(b, radius, 18.0, 60.0, rgba(0, 0, 0, 0.75), op)),
            Strength::None => {}
        }
        match l.border {
            Strength::Soft => out.push(Draw::ring(b, radius, 2.0, rgba(255, 255, 255, 0.35), op)),
            Strength::Strong => out.push(Draw::ring(b, radius, 5.0, rgba(255, 255, 255, 0.9), op)),
            Strength::None => {}
        }
        match &l.kind {
            LayerKind::Background => {
                let fill = Fill::Radial { from: hex("#22223a"), to: hex("#0b0c12"), center: [0.3, 0.2], radii: [1.2, 0.9], stop: 0.7 };
                out.push(Draw::at(src, fill, op).clipped(clip));
            }
            LayerKind::Photo { file, zoom, pan_x, pan_y, turn, dark } => {
                let path = self.set.media_dir.join(file);
                if let Some(t) = self.images.get_turned(&path, super::phys_cover(self.phys()), *turn) {
                    let r = photo_rect(src, t.w as f32, t.h as f32, l.fit != Fit::Fit, *zoom, (*pan_x, *pan_y));
                    let uv = if l.mirror { [1.0, 0.0, 0.0, 1.0] } else { [0.0, 0.0, 1.0, 1.0] };
                    out.push(Draw::at(r, Fill::Tex { tex: t, uv, opaque: false }, op).clipped(clip).dimmed(*dark as f32 / 100.0));
                }
            }
            LayerKind::Projection => {
                if let Some(t) = proj {
                    let pw = proj_width(l);
                    let ph = pw * 9.0 / 16.0;
                    let r = [src[0] + (src[2] - pw) / 2.0, src[1] + (src[3] - ph) / 2.0, pw, ph];
                    out.push(Draw::at(r, Fill::Tex { tex: t.clone(), uv: [0.0, 0.0, 1.0, 1.0], opaque: true }, op).clipped(clip));
                }
            }
            LayerKind::Camera { source, .. } => {
                let id = st.scene_set.camera_of(&l.kind).filter(|id| st.cameras.iter().any(|c| c.id == *id)).map(str::to_string);
                if let Some(id) = id {
                    let tex = self.camera(&id);
                    self.look_cam = true;
                    let cover = l.fit != Fit::Fit;
                    if !cover || tex.is_none() {
                        out.push(Draw::at(src, Fill::Solid([0, 0, 0, 255]), op).clipped(clip));
                    }
                    if let Some(t) = tex {
                        let (r, mut uv) = fit(src, t.w, t.h, cover);
                        if l.mirror {
                            uv = [uv[2], uv[1], uv[0], uv[3]];
                        }
                        out.push(Draw::at(r, Fill::Tex { tex: t, uv, opaque: true }, op).clipped(clip));
                    }
                } else {
                    let title = layer_title(&l.kind, &st.cameras);
                    let sub = if source.is_some() { "desligada" } else { "sem câmera" };
                    let key = format!("nocam:{title}:{sub}");
                    self.scene_cpu(key, src, op, clip, out, used, |c, w, h| paint_nocam(c, w, h, &title, sub));
                }
            }
            LayerKind::Caption => {
                let slide = st.live_slide.as_ref().filter(|s| st.mode == OutputMode::Normal && !s.text.trim().is_empty());
                if let Some(s) = slide {
                    let foot = s.visible_footer(&self.set.text).map(str::to_string);
                    let key = format!("cap:{foot:?}:{}", s.text);
                    let text = s.text.clone();
                    self.scene_cpu(key, src, op, clip, out, used, |c, w, h| paint_caption(c, w, h, foot.as_deref(), &text));
                }
            }
            LayerKind::Name => {
                let speaker = st.scene_set.speaker.clone();
                if !speaker.is_empty() {
                    self.scene_cpu(format!("name:{speaker}"), src, op, clip, out, used, |c, w, h| paint_name(c, w, h, &speaker));
                }
            }
            LayerKind::Logo => {
                let church = if self.set.church.trim().is_empty() { "Igreja".to_string() } else { self.set.church.clone() };
                let corner = l.w < 50.0;
                let key = format!("logo:{church}:{corner}");
                self.scene_cpu(key, src, op, clip, out, used, |c, w, h| paint_logo(c, w, h, &church, corner));
            }
        }
    }

    /// Camada desenhada na CPU do tamanho da caixa `r` (reaproveitada enquanto não muda).
    #[allow(clippy::too_many_arguments)]
    fn scene_cpu(
        &mut self,
        key: String,
        r: [f32; 4],
        op: f32,
        clip: Option<Clip>,
        out: &mut Vec<Draw>,
        used: &mut HashSet<String>,
        paint: impl FnOnce(&mut Canvas, f32, f32),
    ) {
        let s = self.s;
        // Alinhada aos pixels da tela, para o texto não borrar.
        let (pw, ph) = ((r[2] * s).round().max(1.0), (r[3] * s).round().max(1.0));
        let (w, h) = (pw / s, ph / s);
        let key = format!("{key}\u{0}{pw}x{ph}");
        let tex = match self.scene.tex.get(&key) {
            Some(t) => t.clone(),
            None => {
                let mut c = Canvas::sized(w, h, s);
                paint(&mut c, w, h);
                let t = Arc::new(Tex::from_rgba(self.comp.gpu(), c.pm.width(), c.pm.height(), c.data()));
                self.scene.tex.insert(key.clone(), t.clone());
                t
            }
        };
        used.insert(key);
        let (x, y) = ((r[0] * s).round() / s, (r[1] * s).round() / s);
        out.push(Draw::at([x, y, w, h], Fill::Tex { tex, uv: [0.0, 0.0, 1.0, 1.0], opaque: false }, op).clipped(clip));
    }
}

/// Câmera desligada ou sem câmera na vaga (`.nocam`).
fn paint_nocam(c: &mut Canvas, w: f32, h: f32, title: &str, sub: &str) {
    c.linear(0.0, 0.0, w, h, 0.0, 160.0, &[(0.0, hex("#2a2418")), (1.0, hex("#14161d"))]);
    let col = rgba(255, 255, 255, 0.55);
    let mut l1 = c.layout(title, &Style::new(40.0, 700).center().color(col), Some(w));
    let mut l2 = c.layout(sub, &Style::new(26.0, 500).center().color(col), Some(w));
    let top = (h - (64.0 + 10.0 + l1.height + 10.0 + l2.height)) / 2.0;
    c.camera_icon((w - 64.0) / 2.0, top, 64.0, col);
    c.draw(&mut l1, 0.0, top + 74.0, w, 1.0);
    let y2 = top + 84.0 + l1.height;
    c.draw(&mut l2, 0.0, y2, w, 1.0);
}

/// Faixa da legenda (`.cap`): fundo escuro, borda roxa à esquerda, referência e até 3 linhas.
fn paint_caption(c: &mut Canvas, w: f32, h: f32, foot: Option<&str>, text: &str) {
    c.rrect(0.0, 0.0, w, h, 14.0, rgba(10, 12, 20, 0.82));
    c.rect_in_rrect([0.0, 0.0, 10.0, h], [0.0, 0.0, w, h], 14.0, hex("#7c5cff"));
    let (x0, tw) = (46.0, (w - 82.0).max(1.0));
    let mut lr = foot.map(|f| c.layout(&f.to_uppercase(), &Style::new(27.6, 800).spacing(0.08).color(hex("#b6a6ff")), Some(tw)));
    let mut lt = clamp_lines(c, text, &Style::new(46.0, 600).line(1.25), tw, 3);
    let block = lr.as_ref().map_or(0.0, |l| l.height + 6.0) + lt.height;
    let mut y = 22.0 + (h - 48.0 - block) / 2.0;
    if let Some(l) = &mut lr {
        c.draw(l, x0, y, tw, 1.0);
        y += l.height + 6.0;
    }
    c.draw(&mut lt, x0, y, tw, 1.0);
}

/// No máximo `max` linhas; o que passa vira "…" (`line-clamp`).
fn clamp_lines(c: &Canvas, text: &str, st: &Style, w: f32, max: usize) -> Laid {
    let laid = c.layout(text, st, Some(w));
    if laid.lines <= max {
        return laid;
    }
    let chars: Vec<char> = crate::text::pre_line(text).chars().collect();
    let cut = |n: usize| format!("{}…", chars[..n].iter().collect::<String>().trim_end());
    let (mut lo, mut hi) = (0usize, chars.len());
    while lo + 1 < hi {
        let mid = (lo + hi) / 2;
        if c.layout(&cut(mid), st, Some(w)).lines <= max {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    c.layout(&cut(lo), st, Some(w))
}

/// Nome de quem fala (`.nametag`).
fn paint_name(c: &mut Canvas, w: f32, h: f32, name: &str) {
    c.rect(0.0, 0.0, w, h, rgba(8, 9, 14, 0.78));
    c.rect(0.0, 0.0, 14.0, h, hex("#7c5cff"));
    let mut l = c.layout(name, &Style::new(52.0, 800), None);
    let (lw, y) = (l.width.max(1.0), (h - l.height) / 2.0);
    c.draw(&mut l, 50.0, y, lw, 1.0);
}

/// Logo da cena (`.logobox`): o nome da igreja; no canto, menor e sem fundo.
fn paint_logo(c: &mut Canvas, w: f32, h: f32, church: &str, corner: bool) {
    if corner {
        let st = Style::new(34.0, 800).center().shadow(Some(Shadow { dy: 2.0, blur: 10.0, alpha: 0.7 }));
        let mut l = c.layout(church, &st, Some(w));
        let y = (h - l.height) / 2.0;
        c.draw(&mut l, 0.0, y, w, 1.0);
    } else {
        c.rect(0.0, 0.0, w, h, [0, 0, 0, 255]);
        let pad = w * 0.06;
        let mut l = c.layout(church, &Style::new(96.0, 800).center(), Some(w - pad * 2.0));
        let y = (h - l.height) / 2.0;
        c.draw(&mut l, pad, y, w - pad * 2.0, 1.0);
    }
}
