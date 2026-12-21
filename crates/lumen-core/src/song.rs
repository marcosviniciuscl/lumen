//! Formato de letra do Lumen e divisão em slides.
//!
//! ```text
//! [Verso 1]
//! primeira linha
//! segunda linha
//!
//! terceira linha        <- linha em branco = novo slide
//!
//! [Coro]
//! ...
//! ```
//!
//! Seções entre colchetes viram o rótulo do slide. Dentro de uma seção, linhas
//! em branco separam slides, e blocos maiores que `max_lines` são divididos.

use crate::model::Slide;

pub const DEFAULT_MAX_LINES: usize = 4;

pub fn to_slides(lyrics: &str, max_lines: usize) -> Vec<Slide> {
    let max_lines = max_lines.max(1);
    let mut slides = Vec::new();
    let mut label = String::new();
    let mut block: Vec<&str> = Vec::new();

    let flush = |label: &str, block: &mut Vec<&str>, slides: &mut Vec<Slide>| {
        for chunk in block.chunks(max_lines) {
            slides.push(Slide {
                label: if label.is_empty() { "Slide".into() } else { label.to_string() },
                text: chunk.join("\n"),
                footer: None,
                image: None,
            });
        }
        block.clear();
    };

    for raw in lyrics.lines() {
        let line = raw.trim();
        if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            flush(&label, &mut block, &mut slides);
            label = name.trim().to_string();
        } else if line.is_empty() {
            flush(&label, &mut block, &mut slides);
        } else {
            block.push(line);
        }
    }
    flush(&label, &mut block, &mut slides);
    slides
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_sections_and_blank_lines() {
        let lyrics = "[Verso 1]\na\nb\n\nc\n[Coro]\nd\ne\nf\ng\nh\n";
        let s = to_slides(lyrics, 4);
        let got: Vec<_> = s.iter().map(|s| (s.label.as_str(), s.text.as_str())).collect();
        assert_eq!(
            got,
            vec![("Verso 1", "a\nb"), ("Verso 1", "c"), ("Coro", "d\ne\nf\ng"), ("Coro", "h")]
        );
    }

    #[test]
    fn no_sections_uses_generic_label() {
        let s = to_slides("um\ndois", 4);
        assert_eq!(s.len(), 1);
        assert_eq!(s[0].label, "Slide");
    }
}
