//! Quadros das fontes do Lumen (captura de tela e de janela): BGRA, que o telão
//! usa direto, e a cópia reduzida em JPEG para as prévias e as outras telas.
//!
//! Também separa os JPEGs que a webcam manda e comprime a cópia do telão.
//!
//! Fica num pacote à parte para sair otimizado também no desenvolvimento
//! (`[profile.dev.package.lumen-frames]`): sem isso cada quadro em 1080p leva
//! meio segundo.

/// Imagem capturada: BGRA (ou BGRX), linha a linha de cima para baixo.
pub struct Image<'a> {
    pub w: u32,
    pub h: u32,
    pub stride: usize,
    pub data: &'a [u8],
}

/// Quadro sem compressão (BGRA ou BGRX), guardado para o telão. Os pixels começam em `start`.
pub struct Raw {
    pub w: u32,
    pub h: u32,
    pub stride: usize,
    pub start: usize,
    pub data: Vec<u8>,
}

impl Raw {
    pub fn pixels(&self) -> &[u8] {
        &self.data[self.start..]
    }
}

/// JPEG de qualidade 80 (vazio se falhar).
pub fn encode_jpeg(rgb: &[u8], w: u32, h: u32) -> Vec<u8> {
    let mut out = Vec::with_capacity(rgb.len() / 8);
    match image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 80).encode(rgb, w, h, image::ExtendedColorType::Rgb8) {
        Ok(()) => out,
        Err(_) => vec![],
    }
}

/// RGBA → RGB, do mesmo tamanho (a cópia do telão).
pub fn rgba_to_rgb(rgba: &[u8]) -> Vec<u8> {
    let mut out = vec![0u8; rgba.len() / 4 * 3];
    for (d, p) in out.as_chunks_mut::<3>().0.iter_mut().zip(rgba.as_chunks::<4>().0) {
        *d = [p[0], p[1], p[2]];
    }
    out
}

/// RGBX (como a libmpv entrega) → RGB que cabe em `max_w`×`max_h`.
pub fn rgbx_to_rgb(img: &Image, max_w: u32, max_h: u32) -> (Vec<u8>, u32, u32) {
    let (mut rgb, w, h) = to_rgb(img, max_w, max_h);
    for p in rgb.as_chunks_mut::<3>().0 {
        p.swap(0, 2);
    }
    (rgb, w, h)
}

/// Gira `turns` quartos de volta no sentido horário (vídeo gravado com o celular em pé).
pub fn turn_rgb(rgb: Vec<u8>, w: u32, h: u32, turns: u8) -> (Vec<u8>, u32, u32) {
    let Some(img) = image::RgbImage::from_raw(w, h, rgb) else { return (vec![], 0, 0) };
    let img = match turns % 4 {
        1 => image::imageops::rotate90(&img),
        2 => image::imageops::rotate180(&img),
        3 => image::imageops::rotate270(&img),
        _ => img,
    };
    let (w, h) = img.dimensions();
    (img.into_raw(), w, h)
}

/// Tira de `buf` o primeiro JPEG inteiro (o ffmpeg manda um atrás do outro). `None` = ainda não
/// chegou inteiro; o que sobrou fica para a próxima leitura.
pub fn next_jpeg(buf: &mut Vec<u8>) -> Option<Vec<u8>> {
    let Some(start) = buf.windows(2).position(|w| w == [0xFF, 0xD8]) else {
        buf.clear();
        return None;
    };
    let Some(end) = buf[start + 2..].windows(2).position(|w| w == [0xFF, 0xD9]) else {
        buf.drain(..start);
        return None;
    };
    let end = start + 2 + end + 2;
    let jpg = buf[start..end].to_vec();
    buf.drain(..end);
    Some(jpg)
}

/// BGRA → RGB, reduzindo para caber em `max_w`×`max_h` (média dos pontos de
/// cada área, para o texto não serrilhar).
pub fn to_rgb(img: &Image, max_w: u32, max_h: u32) -> (Vec<u8>, u32, u32) {
    let (w, h) = (img.w.max(1), img.h.max(1));
    let s = (max_w as f64 / w as f64).min(max_h as f64 / h as f64).min(1.0);
    let ow = ((w as f64 * s).round() as u32).max(1);
    let oh = ((h as f64 * s).round() as u32).max(1);
    let mut out = vec![0u8; (ow * oh * 3) as usize];
    if ow == w && oh == h {
        for (y, line) in out.chunks_exact_mut(w as usize * 3).enumerate() {
            let src = &img.data[y * img.stride..y * img.stride + w as usize * 4];
            for (d, p) in line.as_chunks_mut::<3>().0.iter_mut().zip(src.as_chunks::<4>().0) {
                d[0] = p[2];
                d[1] = p[1];
                d[2] = p[0];
            }
        }
        return (out, w, h);
    }
    let xs: Vec<(usize, usize)> = (0..ow)
        .map(|x| {
            let a = (x as u64 * w as u64 / ow as u64) as usize;
            let b = (((x + 1) as u64 * w as u64 / ow as u64) as usize).max(a + 1);
            (a, b)
        })
        .collect();
    let mut acc = vec![0u32; ow as usize * 3];
    for y in 0..oh as usize {
        let a = y * h as usize / oh as usize;
        let b = ((y + 1) * h as usize / oh as usize).max(a + 1);
        acc.iter_mut().for_each(|v| *v = 0);
        for sy in a..b {
            let row = &img.data[sy * img.stride..];
            for (i, &(x0, x1)) in xs.iter().enumerate() {
                for p in row[x0 * 4..x1 * 4].as_chunks::<4>().0 {
                    acc[i * 3] += p[2] as u32;
                    acc[i * 3 + 1] += p[1] as u32;
                    acc[i * 3 + 2] += p[0] as u32;
                }
            }
        }
        let line = &mut out[y * ow as usize * 3..(y + 1) * ow as usize * 3];
        for (i, &(x0, x1)) in xs.iter().enumerate() {
            let n = ((x1 - x0) * (b - a)) as u32;
            for c in 0..3 {
                line[i * 3 + c] = (acc[i * 3 + c] / n) as u8;
            }
        }
    }
    (out, ow, oh)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mpv_frame_keeps_colors_and_turns_upright() {
        // Vermelho e azul, lado a lado; a linha tem sobra (stride).
        let data = [255, 0, 0, 0, 0, 0, 255, 0, 9, 9, 9, 9];
        let (rgb, w, h) = rgbx_to_rgb(&Image { w: 2, h: 1, stride: 12, data: &data }, 10, 10);
        assert_eq!((w, h, rgb.as_slice()), (2, 1, [255, 0, 0, 0, 0, 255].as_slice()));
        // Um quarto de volta horário: o da esquerda vai para cima.
        let (rgb, w, h) = turn_rgb(rgb, w, h, 1);
        assert_eq!((w, h, rgb.as_slice()), (1, 2, [255, 0, 0, 0, 0, 255].as_slice()));
    }

    #[test]
    fn reduces_with_average() {
        // 4×2 BGRA → cabe em 2×1: média de cada bloco 2×2.
        let mut data = vec![];
        for v in [0u8, 100, 200, 40, 0, 100, 200, 40] {
            data.extend([v, v, v, 255]);
        }
        let img = Image { w: 4, h: 2, stride: 16, data: &data };
        let (rgb, w, h) = to_rgb(&img, 2, 1);
        assert_eq!((w, h), (2, 1));
        assert_eq!(rgb, vec![50, 50, 50, 120, 120, 120]);
    }

    #[test]
    fn splits_concatenated_jpegs_across_reads() {
        let mut buf = vec![0x00, 0xFF, 0xD8, 1, 2, 0xFF, 0xD9, 0xFF, 0xD8, 3];
        assert_eq!(next_jpeg(&mut buf), Some(vec![0xFF, 0xD8, 1, 2, 0xFF, 0xD9]));
        assert_eq!(next_jpeg(&mut buf), None);
        assert_eq!(buf, vec![0xFF, 0xD8, 3], "o pedaço do próximo fica para a próxima leitura");
        buf.extend([4, 0xFF, 0xD9]);
        assert_eq!(next_jpeg(&mut buf), Some(vec![0xFF, 0xD8, 3, 4, 0xFF, 0xD9]));
        assert!(buf.is_empty());
    }

    #[test]
    fn drops_the_alpha() {
        assert_eq!(rgba_to_rgb(&[1, 2, 3, 255, 4, 5, 6, 0]), vec![1, 2, 3, 4, 5, 6]);
    }

    #[test]
    fn swaps_blue_and_red() {
        let data = [1u8, 2, 3, 255, 4, 5, 6, 255];
        let img = Image { w: 2, h: 1, stride: 8, data: &data };
        let (rgb, w, h) = to_rgb(&img, 1920, 1080);
        assert_eq!((w, h), (2, 1));
        assert_eq!(rgb, vec![3, 2, 1, 6, 5, 4]);
    }

    #[test]
    fn encodes_jpeg() {
        let rgb = vec![128u8; 16 * 8 * 3];
        let jpg = encode_jpeg(&rgb, 16, 8);
        assert_eq!(&jpg[..2], &[0xFF, 0xD8]);
    }
}
