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
//! em branco separam slides, e blocos maiores que `max_lines` são divididos
//! em partes do mesmo tamanho (5 linhas com máximo 4 viram 3 + 2, não 4 + 1).

use crate::model::Slide;

pub const DEFAULT_MAX_LINES: usize = 4;

pub fn to_slides(lyrics: &str, max_lines: usize) -> Vec<Slide> {
    let max_lines = max_lines.max(1);
    let mut slides = Vec::new();
    let mut label = String::new();
    let mut block: Vec<&str> = Vec::new();

    let flush = |label: &str, block: &mut Vec<&str>, slides: &mut Vec<Slide>| {
        if block.is_empty() {
            return;
        }
        let parts = block.len().div_ceil(max_lines);
        let size = block.len().div_ceil(parts);
        for chunk in block.chunks(size) {
            slides.push(Slide::new(if label.is_empty() { "Slide" } else { label }, chunk.join("\n")));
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
            vec![("Verso 1", "a\nb"), ("Verso 1", "c"), ("Coro", "d\ne\nf"), ("Coro", "g\nh")]
        );
    }

    #[test]
    fn long_blocks_split_evenly() {
        let s = to_slides("1\n2\n3\n4\n5", 4);
        let got: Vec<_> = s.iter().map(|s| s.text.as_str()).collect();
        assert_eq!(got, vec!["1\n2\n3", "4\n5"]);
        assert_eq!(to_slides("1\n2\n3\n4\n5\n6\n7", usize::MAX).len(), 1, "livre não divide");
    }

    #[test]
    fn no_sections_uses_generic_label() {
        let s = to_slides("um\ndois", 4);
        assert_eq!(s.len(), 1);
        assert_eq!(s[0].label, "Slide");
    }
}
