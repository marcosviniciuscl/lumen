//! Desenho 2D na CPU (tiny-skia) em coordenadas do quadro 1920×1080,
//! já na escala física da tela. Usado para as camadas que mudam pouco:
//! texto do slide, aviso, logo, relógio e interativos.

use tiny_skia::{
    Color, FillRule, GradientStop, LineCap, LineJoin, LinearGradient, Mask, Paint, PathBuilder, Pixmap, Point, RadialGradient, Rect, SpreadMode,
    Stroke, Transform,
};

use crate::text::{fonts, pre_line, Laid, Style};
use crate::{H, W};

pub struct Canvas {
    pub pm: Pixmap,
    /// Pixels físicos por px do quadro.
    pub s: f32,
}

/// `#rrggbb` → RGBA.
pub fn hex(c: &str) -> [u8; 4] {
    let c = c.trim().trim_start_matches('#');
    let p = |i: usize| u8::from_str_radix(c.get(i..i + 2).unwrap_or("00"), 16).unwrap_or(0);
    match c.len() {
        3 => {
            let q = |i: usize| u8::from_str_radix(&c[i..i + 1].repeat(2), 16).unwrap_or(0);
            [q(0), q(1), q(2), 255]
        }
        8 => [p(0), p(2), p(4), p(6)],
        _ => [p(0), p(2), p(4), 255],
    }
}

pub fn rgba(r: u8, g: u8, b: u8, a: f32) -> [u8; 4] {
    [r, g, b, (a.clamp(0.0, 1.0) * 255.0).round() as u8]
}

fn color(c: [u8; 4]) -> Color {
    Color::from_rgba8(c[0], c[1], c[2], c[3])
}

impl Canvas {
    /// Imagem transparente do tamanho do quadro na escala `s`.
    pub fn new(s: f32) -> Self {
        let w = ((W as f32 * s).round() as u32).max(1);
        let h = ((H as f32 * s).round() as u32).max(1);
        Self { pm: Pixmap::new(w, h).expect("tamanho válido"), s }
    }

    /// Imagem transparente de `w`×`h` px do quadro na escala `s` (uma camada da cena).
    pub fn sized(w: f32, h: f32, s: f32) -> Self {
        let pw = ((w * s).round() as u32).max(1);
        let ph = ((h * s).round() as u32).max(1);
        Self { pm: Pixmap::new(pw, ph).expect("tamanho válido"), s }
    }

    /// Retângulo só dentro do retângulo arredondado `clip` (a borda esquerda da legenda).
    pub fn rect_in_rrect(&mut self, r: [f32; 4], clip: [f32; 4], radius: f32, c: [u8; 4]) {
        let (Some(path), Some(mut mask)) = (Self::rrect_path(clip[0], clip[1], clip[2], clip[3], radius), Mask::new(self.pm.width(), self.pm.height())) else {
            return;
        };
        let tf = self.tf();
        mask.fill_path(&path, FillRule::Winding, true, tf);
        if let Some(rect) = Rect::from_xywh(r[0], r[1], r[2], r[3]) {
            let mut p = Paint::default();
            p.set_color(color(c));
            p.anti_alias = true;
            self.pm.fill_rect(rect, &p, tf, Some(&mask));
        }
    }

    /// O ícone "camera" do `Icon.svelte` (traço 2 num quadrado de 24) em `size` px.
    pub fn camera_icon(&mut self, x: f32, y: f32, size: f32, c: [u8; 4]) {
        let k = 1.104_569_5; // quarto de círculo de raio 2
        let mut pb = PathBuilder::new();
        pb.move_to(23.0, 19.0);
        pb.cubic_to(23.0, 19.0 + k, 21.0 + k, 21.0, 21.0, 21.0);
        pb.line_to(3.0, 21.0);
        pb.cubic_to(3.0 - k, 21.0, 1.0, 19.0 + k, 1.0, 19.0);
        pb.line_to(1.0, 8.0);
        pb.cubic_to(1.0, 8.0 - k, 3.0 - k, 6.0, 3.0, 6.0);
        pb.line_to(7.0, 6.0);
        pb.line_to(9.0, 3.0);
        pb.line_to(15.0, 3.0);
        pb.line_to(17.0, 6.0);
        pb.line_to(21.0, 6.0);
        pb.cubic_to(21.0 + k, 6.0, 23.0, 8.0 - k, 23.0, 8.0);
        pb.close();
        pb.push_circle(12.0, 13.0, 4.0);
        let Some(path) = pb.finish() else { return };
        let mut p = Paint::default();
        p.set_color(color(c));
        p.anti_alias = true;
        let st = Stroke { width: 2.0, line_cap: LineCap::Round, line_join: LineJoin::Round, ..Default::default() };
        let u = size / 24.0 * self.s;
        let tf = Transform::from_row(u, 0.0, 0.0, u, x * self.s, y * self.s);
        self.pm.stroke_path(&path, &p, &st, tf, None);
    }

    fn tf(&self) -> Transform {
        Transform::from_scale(self.s, self.s)
    }

    pub fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, c: [u8; 4]) {
        if let Some(r) = Rect::from_xywh(x, y, w, h) {
            let mut p = Paint::default();
            p.set_color(color(c));
            let tf = self.tf();
            self.pm.fill_rect(r, &p, tf, None);
        }
    }

    fn rrect_path(x: f32, y: f32, w: f32, h: f32, r: f32) -> Option<tiny_skia::Path> {
        let r = r.min(w / 2.0).min(h / 2.0).max(0.0);
        // Aproximação de um quarto de círculo por curva cúbica.
        let k = r * 0.552_284_8;
        let mut pb = PathBuilder::new();
        pb.move_to(x + r, y);
        pb.line_to(x + w - r, y);
        pb.cubic_to(x + w - r + k, y, x + w, y + r - k, x + w, y + r);
        pb.line_to(x + w, y + h - r);
        pb.cubic_to(x + w, y + h - r + k, x + w - r + k, y + h, x + w - r, y + h);
        pb.line_to(x + r, y + h);
        pb.cubic_to(x + r - k, y + h, x, y + h - r + k, x, y + h - r);
        pb.line_to(x, y + r);
        pb.cubic_to(x, y + r - k, x + r - k, y, x + r, y);
        pb.close();
        pb.finish()
    }

    pub fn rrect(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, c: [u8; 4]) {
        let mut p = Paint::default();
        p.set_color(color(c));
        p.anti_alias = true;
        self.fill(Self::rrect_path(x, y, w, h, r), &p);
    }

    /// Contorno (anel) de um retângulo arredondado.
    #[allow(clippy::too_many_arguments)]
    pub fn rrect_ring(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, width: f32, c: [u8; 4]) {
        let mut p = Paint::default();
        p.set_color(color(c));
        p.anti_alias = true;
        if let Some(path) = Self::rrect_path(x - width, y - width, w + width * 2.0, h + width * 2.0, r + width) {
            let mut pb = PathBuilder::new();
            pb.push_path(&path);
            if let Some(inner) = Self::rrect_path(x, y, w, h, r) {
                pb.push_path(&inner);
            }
            if let Some(ring) = pb.finish() {
                let tf = self.tf();
                self.pm.fill_path(&ring, &p, FillRule::EvenOdd, tf, None);
            }
        }
    }

    pub fn circle(&mut self, cx: f32, cy: f32, r: f32, c: [u8; 4]) {
        let mut p = Paint::default();
        p.set_color(color(c));
        p.anti_alias = true;
        self.fill(PathBuilder::from_circle(cx, cy, r), &p);
    }

    fn fill(&mut self, path: Option<tiny_skia::Path>, p: &Paint) {
        if let Some(path) = path {
            let tf = self.tf();
            self.pm.fill_path(&path, p, FillRule::Winding, tf, None);
        }
    }

    /// Degradê linear como o `linear-gradient(<ângulo>deg, a, b)` do CSS.
    #[allow(clippy::too_many_arguments)]
    pub fn linear(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, deg: f32, stops: &[(f32, [u8; 4])]) {
        let (p0, p1) = css_gradient_line(x, y, w, h, deg);
        let stops = stops.iter().map(|(o, c)| GradientStop::new(*o, color(*c))).collect();
        if let Some(sh) = LinearGradient::new(p0, p1, stops, SpreadMode::Pad, Transform::identity()) {
            let p = Paint { shader: sh, anti_alias: true, ..Default::default() };
            self.fill(Self::rrect_path(x, y, w, h, r), &p);
        }
    }

    /// Degradê radial (elipse centrada em `c`, raios `rx` × `ry`).
    pub fn radial(&mut self, cx: f32, cy: f32, rx: f32, ry: f32, stops: &[(f32, [u8; 4])]) {
        let stops = stops.iter().map(|(o, c)| GradientStop::new(*o, color(*c))).collect();
        // Círculo de raio 1 esticado para a elipse.
        let tf = Transform::from_row(rx, 0.0, 0.0, ry, cx, cy);
        if let Some(sh) = RadialGradient::new(Point::from_xy(0.0, 0.0), 0.0, Point::from_xy(0.0, 0.0), 1.0, stops, SpreadMode::Pad, tf) {
            let p = Paint { shader: sh, ..Default::default() };
            self.fill(Some(PathBuilder::from_rect(Rect::from_xywh(0.0, 0.0, W as f32, H as f32).unwrap())), &p);
        }
    }

    /// Diagrama um texto (já com `pre-line`).
    pub fn layout(&self, text: &str, st: &Style, max_w: Option<f32>) -> Laid {
        fonts().lock().unwrap().layout(&pre_line(text), st, max_w, self.s)
    }

    pub fn draw(&mut self, laid: &mut Laid, x: f32, y: f32, box_w: f32, opacity: f32) {
        fonts().lock().unwrap().draw(laid, &mut self.pm, x, y, box_w, opacity);
    }

    /// Texto numa caixa: diagrama e desenha. Devolve a altura usada.
    pub fn text(&mut self, text: &str, st: &Style, x: f32, y: f32, box_w: f32) -> f32 {
        let mut laid = self.layout(text, st, Some(box_w));
        let h = laid.height;
        self.draw(&mut laid, x, y, box_w, 1.0);
        h
    }

    /// Largura de um texto numa linha só.
    pub fn width_of(&self, text: &str, st: &Style) -> f32 {
        self.layout(text, st, None).width
    }

    /// Código QR (preto no branco) num quadrado.
    pub fn qr(&mut self, data: &str, x: f32, y: f32, size: f32) {
        let Ok(code) = qrcode::QrCode::new(data.as_bytes()) else { return };
        let n = code.width();
        let quiet = 1usize;
        let cell = size / (n + quiet * 2) as f32;
        let colors = code.to_colors();
        for (i, c) in colors.iter().enumerate() {
            if *c == qrcode::Color::Dark {
                let (cx, cy) = (i % n + quiet, i / n + quiet);
                self.rect(x + cx as f32 * cell, y + cy as f32 * cell, cell + 0.3, cell + 0.3, [0, 0, 0, 255]);
            }
        }
    }

    /// Pixels RGBA pré-multiplicados.
    pub fn data(&self) -> &[u8] {
        self.pm.data()
    }
}

/// Linha do degradê do CSS para um ângulo (0deg = para cima, sentido horário).
fn css_gradient_line(x: f32, y: f32, w: f32, h: f32, deg: f32) -> (Point, Point) {
    let a = deg.to_radians();
    let (dx, dy) = (a.sin(), -a.cos());
    let half = (w * dx.abs() + h * dy.abs()) / 2.0;
    let (cx, cy) = (x + w / 2.0, y + h / 2.0);
    (Point::from_xy(cx - dx * half, cy - dy * half), Point::from_xy(cx + dx * half, cy + dy * half))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_colors() {
        assert_eq!(hex("#ffb547"), [255, 181, 71, 255]);
        assert_eq!(hex("#fff"), [255, 255, 255, 255]);
        assert_eq!(hex("00000080"), [0, 0, 0, 128]);
    }

    #[test]
    fn gradient_line_135deg_goes_top_left_to_bottom_right() {
        let (a, b) = css_gradient_line(0.0, 0.0, 100.0, 100.0, 135.0);
        assert!(a.x < b.x && a.y < b.y);
    }
}
