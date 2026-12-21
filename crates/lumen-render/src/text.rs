//! Texto: diagramação com o cosmic-text e desenho na CPU (tiny-skia).
//!
//! O texto do telão muda pouco (a cada slide), então é desenhado uma vez
//! numa imagem do tamanho real da tela e enviado à placa de vídeo como
//! textura. Tudo em pixels físicos: nítido em 1080p e em 4K.

use std::sync::{Mutex, OnceLock};

use cosmic_text::{Align, Attrs, Buffer, Color, Family, FontSystem, Metrics, Shaping, SwashCache, Weight, Wrap};
use tiny_skia::Pixmap;

pub struct Fonts {
    fs: FontSystem,
    cache: SwashCache,
    family: Option<String>,
    /// Fontes pedidas pelo nome: instalada ou não.
    known: std::collections::HashMap<String, bool>,
}

static FONTS: OnceLock<Mutex<Fonts>> = OnceLock::new();

/// As fontes do sistema, carregadas uma vez para todos os telões.
pub fn fonts() -> &'static Mutex<Fonts> {
    FONTS.get_or_init(|| Mutex::new(Fonts::new()))
}

impl Fonts {
    fn new() -> Self {
        let fs = FontSystem::new();
        // A Inter é a fonte do design; sem ela, a sem serifa do sistema.
        let family = ["Inter", "Inter Variable", "Segoe UI", "Cantarell", "Noto Sans", "DejaVu Sans"]
            .into_iter()
            .find(|f| fs.db().faces().any(|face| face.families.iter().any(|(n, _)| n == f)))
            .map(str::to_string);
        Self { fs, cache: SwashCache::new(), family, known: Default::default() }
    }

    /// A fonte pedida, se estiver instalada.
    fn installed(&mut self, name: &str) -> bool {
        if let Some(&ok) = self.known.get(name) {
            return ok;
        }
        let ok = self.fs.db().faces().any(|face| face.families.iter().any(|(n, _)| n.eq_ignore_ascii_case(name)));
        self.known.insert(name.to_string(), ok);
        ok
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Shadow {
    /// Deslocamento para baixo (px do quadro 1920×1080).
    pub dy: f32,
    /// Raio do desfoque, como o `text-shadow` do CSS.
    pub blur: f32,
    /// Opacidade da sombra (preta).
    pub alpha: f32,
}

#[derive(Debug, Clone)]
pub struct Style {
    /// Tamanho em px do quadro 1920×1080.
    pub size: f32,
    /// Altura da linha (multiplicador).
    pub line: f32,
    pub weight: u16,
    /// RGBA comum (não pré-multiplicado).
    pub color: [u8; 4],
    pub align: Align,
    /// Espaço entre letras, em em.
    pub spacing: f32,
    pub shadow: Option<Shadow>,
    /// Linhas com larguras parecidas (`text-wrap: balance`).
    pub balance: bool,
    /// Família da fonte (`None` = a padrão; sem ela instalada, também).
    pub family: Option<String>,
}

impl Default for Style {
    fn default() -> Self {
        Self { size: 40.0, line: 1.2, weight: 400, color: [255, 255, 255, 255], align: Align::Left, spacing: 0.0, shadow: None, balance: false, family: None }
    }
}

impl Style {
    pub fn new(size: f32, weight: u16) -> Self {
        Self { size, weight, ..Self::default() }
    }
    pub fn center(mut self) -> Self {
        self.align = Align::Center;
        self
    }
    pub fn right(mut self) -> Self {
        self.align = Align::Right;
        self
    }
    pub fn align(mut self, a: Align) -> Self {
        self.align = a;
        self
    }
    pub fn family(mut self, f: Option<&str>) -> Self {
        self.family = f.map(str::to_string);
        self
    }
    pub fn color(mut self, c: [u8; 4]) -> Self {
        self.color = c;
        self
    }
    pub fn line(mut self, l: f32) -> Self {
        self.line = l;
        self
    }
    pub fn spacing(mut self, em: f32) -> Self {
        self.spacing = em;
        self
    }
    pub fn shadow(mut self, s: Option<Shadow>) -> Self {
        self.shadow = s;
        self
    }
    pub fn balance(mut self) -> Self {
        self.balance = true;
        self
    }
}

/// Texto já diagramado, pronto para medir e desenhar.
pub struct Laid {
    buf: Buffer,
    style: Style,
    /// Escala do quadro para pixels físicos.
    s: f32,
    /// Largura (física) usada para alinhar as linhas.
    wrap_w: f32,
    /// Medidas no quadro 1920×1080.
    pub width: f32,
    pub height: f32,
    pub lines: usize,
    /// Alguma palavra sozinha não coube na largura.
    pub overflow: bool,
}

/// `white-space: pre-line`: junta espaços, mantém as quebras de linha.
pub fn pre_line(text: &str) -> String {
    text.lines().map(|l| l.split_whitespace().collect::<Vec<_>>().join(" ")).collect::<Vec<_>>().join("\n")
}

impl Fonts {
    fn attrs<'a>(&'a self, st: &'a Style) -> Attrs<'a> {
        let chosen = st.family.as_deref().filter(|f| self.known.get(*f).copied().unwrap_or(false));
        let fam = match chosen.or(self.family.as_deref()) {
            Some(f) => Family::Name(f),
            None => Family::SansSerif,
        };
        let mut a = Attrs::new().family(fam).weight(Weight(st.weight));
        if st.spacing != 0.0 {
            a = a.letter_spacing(st.spacing);
        }
        a
    }

    fn measure(buf: &Buffer) -> (f32, usize) {
        let mut w: f32 = 0.0;
        let mut n = 0;
        for r in buf.layout_runs() {
            w = w.max(r.line_w);
            n += 1;
        }
        (w, n)
    }

    /// Diagrama `text` com largura máxima `max_w` (px do quadro; `None` = sem
    /// quebrar), na escala `s` (pixels físicos por px do quadro).
    pub fn layout(&mut self, text: &str, st: &Style, max_w: Option<f32>, s: f32) -> Laid {
        let metrics = Metrics::new(st.size * s, st.size * st.line * s);
        let mut buf = Buffer::new_empty(metrics);
        buf.set_wrap(Wrap::Word);
        let phys_w = max_w.map(|w| w * s);
        buf.set_size(phys_w, None);
        if let Some(f) = &st.family {
            self.installed(f);
        }
        let attrs = self.attrs(st);
        buf.set_text(text, &attrs, Shaping::Advanced, Some(st.align));
        buf.shape_until_scroll(&mut self.fs, false);
        let (mut w, n) = Self::measure(&buf);
        let mut wrap_w = phys_w.unwrap_or(w);
        // Equilibra: a menor largura que mantém o mesmo número de linhas.
        if st.balance && n > 1 {
            if let Some(full) = phys_w {
                let (mut lo, mut hi) = (full * 0.3, full);
                for _ in 0..9 {
                    let mid = (lo + hi) / 2.0;
                    buf.set_size(Some(mid), None);
                    buf.shape_until_scroll(&mut self.fs, false);
                    let (mw, mn) = Self::measure(&buf);
                    if mn == n && mw <= mid + 0.5 {
                        hi = mid;
                    } else {
                        lo = mid;
                    }
                }
                buf.set_size(Some(hi), None);
                buf.shape_until_scroll(&mut self.fs, false);
                w = Self::measure(&buf).0;
                wrap_w = hi;
            }
        }
        let overflow = phys_w.is_some_and(|pw| w > pw + 0.5);
        Laid {
            buf,
            style: st.clone(),
            s,
            wrap_w,
            width: w / s,
            height: n as f32 * st.size * st.line,
            lines: n,
            overflow,
        }
    }

    /// Desenha o texto com o canto de cima à esquerda da caixa em (x, y) e
    /// a caixa com largura `box_w` (px do quadro): o alinhamento é dentro dela.
    pub fn draw(&mut self, laid: &mut Laid, pm: &mut Pixmap, x: f32, y: f32, box_w: f32, opacity: f32) {
        let s = laid.s;
        // A diagramação usou `wrap_w`; centraliza esse bloco na caixa pedida.
        let off = match laid.style.align {
            Align::Center => (box_w * s - laid.wrap_w) / 2.0,
            Align::Right | Align::End => box_w * s - laid.wrap_w,
            _ => 0.0,
        };
        let ox = x * s + off;
        let oy = y * s;
        if let Some(sh) = laid.style.shadow {
            self.draw_shadow(laid, pm, ox, oy, sh, opacity);
        }
        let [r, g, b, a] = laid.style.color;
        let a = (a as f32 * opacity).round() as u8;
        let (w, h) = (pm.width() as i32, pm.height() as i32);
        let data = pm.data_mut();
        laid.buf.draw(&mut self.fs, &mut self.cache, Color::rgba(r, g, b, a), |gx, gy, gw, gh, c| {
            // O cosmic-text dá só a cobertura do glifo: a transparência da
            // cor (rodapé a 75%, alternativas apagadas do quiz) entra aqui.
            let ca = ((c.a() as u32 * a as u32 + 127) / 255) as u8;
            if ca == 0 {
                return;
            }
            for yy in gy..gy + gh as i32 {
                let py = oy as i32 + yy;
                if py < 0 || py >= h {
                    continue;
                }
                for xx in gx..gx + gw as i32 {
                    let px = ox as i32 + xx;
                    if px < 0 || px >= w {
                        continue;
                    }
                    blend(data, ((py * w + px) * 4) as usize, [c.r(), c.g(), c.b()], ca);
                }
            }
        });
    }

    fn draw_shadow(&mut self, laid: &mut Laid, pm: &mut Pixmap, ox: f32, oy: f32, sh: Shadow, opacity: f32) {
        let s = laid.s;
        let rad = (sh.blur * s / 2.0).ceil().max(1.0) as i32;
        let pad = rad * 3;
        let bw = (laid.wrap_w.ceil() as i32) + pad * 2;
        let bh = (laid.height * s).ceil() as i32 + pad * 2;
        if bw <= 0 || bh <= 0 {
            return;
        }
        let mut mask = vec![0u8; (bw * bh) as usize];
        laid.buf.draw(&mut self.fs, &mut self.cache, Color::rgba(0, 0, 0, 255), |gx, gy, gw, gh, c| {
            for yy in gy..gy + gh as i32 {
                for xx in gx..gx + gw as i32 {
                    let (mx, my) = (xx + pad, yy + pad);
                    if mx >= 0 && my >= 0 && mx < bw && my < bh {
                        let i = (my * bw + mx) as usize;
                        mask[i] = mask[i].max(c.a());
                    }
                }
            }
        });
        // Três passadas de caixa ≈ desfoque gaussiano.
        let r = (rad / 2).max(1) as usize;
        for _ in 0..3 {
            box_blur(&mut mask, bw as usize, bh as usize, r);
        }
        let alpha = sh.alpha * opacity;
        let (w, h) = (pm.width() as i32, pm.height() as i32);
        let data = pm.data_mut();
        let (sx, sy) = (ox as i32 - pad, (oy + sh.dy * s) as i32 - pad);
        for my in 0..bh {
            let py = sy + my;
            if py < 0 || py >= h {
                continue;
            }
            for mx in 0..bw {
                let px = sx + mx;
                if px < 0 || px >= w {
                    continue;
                }
                let m = mask[(my * bw + mx) as usize];
                if m == 0 {
                    continue;
                }
                let a = (m as f32 * alpha).round() as u8;
                blend(data, ((py * w + px) * 4) as usize, [0, 0, 0], a);
            }
        }
    }
}

/// Mistura uma cor (alfa comum) sobre um pixel pré-multiplicado.
#[inline]
pub(crate) fn blend(data: &mut [u8], i: usize, rgb: [u8; 3], a: u8) {
    let a32 = a as u32;
    let inv = 255 - a32;
    for k in 0..3 {
        let src = rgb[k] as u32 * a32 / 255;
        data[i + k] = (src + data[i + k] as u32 * inv / 255).min(255) as u8;
    }
    data[i + 3] = (a32 + data[i + 3] as u32 * inv / 255).min(255) as u8;
}

fn box_blur(m: &mut [u8], w: usize, h: usize, r: usize) {
    let mut tmp = vec![0u8; m.len()];
    let d = (2 * r + 1) as u32;
    for y in 0..h {
        let row = &m[y * w..(y + 1) * w];
        let mut acc: u32 = 0;
        acc += row[..=r.min(w - 1)].iter().map(|v| *v as u32).sum::<u32>();
        for x in 0..w {
            tmp[y * w + x] = (acc / d) as u8;
            if x + r + 1 < w {
                acc += row[x + r + 1] as u32;
            }
            if x >= r {
                acc -= row[x - r] as u32;
            }
        }
    }
    for x in 0..w {
        let mut acc: u32 = 0;
        for y in 0..=r.min(h - 1) {
            acc += tmp[y * w + x] as u32;
        }
        for y in 0..h {
            m[y * w + x] = (acc / d) as u8;
            if y + r + 1 < h {
                acc += tmp[(y + r + 1) * w + x] as u32;
            }
            if y >= r {
                acc -= tmp[(y - r) * w + x] as u32;
            }
        }
    }
}
