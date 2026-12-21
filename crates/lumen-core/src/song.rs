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
//!
//! Músicas podem ter cifra (ver [`crate::chords`]): linhas de acordes (também
//! `[Intro] D G` e `Solo: Em C`) e tablaturas não vão para o telão; ficam em
//! `Slide::chords`, junto da letra.

use crate::chords::{self, ChordRow};
use crate::model::Slide;

pub const DEFAULT_MAX_LINES: usize = 4;

/// Letra de música (com ou sem cifra) em slides.
pub fn to_slides(lyrics: &str, max_lines: usize) -> Vec<Slide> {
    parse(lyrics, max_lines, true)
}

/// Texto comum (avisos, textos livres): nenhuma linha é tratada como acorde.
pub fn text_slides(text: &str, max_lines: usize) -> Vec<Slide> {
    parse(text, max_lines, false)
}

/// Linha de letra com a cifra que vem antes dela (introduções, a linha de
/// acordes de cima).
struct Line {
    text: String,
    rows: Vec<ChordRow>,
}

/// Acordes sobre a letra, sem o recuo que as duas linhas têm em comum.
fn align(chords: &str, lyric: &str) -> ChordRow {
    let indent = |s: &str| s.len() - s.trim_start().len();
    let cut = indent(chords).min(indent(lyric));
    ChordRow { chords: chords[cut..].trim_end().to_string(), text: lyric[cut..].trim_end().to_string() }
}

fn parse(lyrics: &str, max_lines: usize, with_chords: bool) -> Vec<Slide> {
    let max_lines = max_lines.max(1);
    let mut slides: Vec<Slide> = Vec::new();
    let mut label = String::new();
    let mut block: Vec<Line> = Vec::new();
    // Linha de acordes esperando a letra de baixo.
    let mut above: Option<String> = None;
    // Linhas só de cifra (introdução, solo) esperando a próxima letra.
    let mut pre: Vec<ChordRow> = Vec::new();

    let flush = |label: &str, block: &mut Vec<Line>, slides: &mut Vec<Slide>| {
        if block.is_empty() {
            return;
        }
        let parts = block.len().div_ceil(max_lines);
        let size = block.len().div_ceil(parts);
        for chunk in block.chunks(size) {
            let text = chunk.iter().map(|l| l.text.as_str()).collect::<Vec<_>>().join("\n");
            let mut slide = Slide::new(if label.is_empty() { "Slide" } else { label }, text);
            let rows: Vec<ChordRow> = chunk.iter().flat_map(|l| l.rows.iter().cloned()).collect();
            if rows.iter().any(|r| !r.chords.trim().is_empty()) {
                slide.chords = rows;
            }
            slides.push(slide);
        }
        block.clear();
    };
    let instrumental = |line: String| ChordRow { chords: line, text: String::new() };

    for raw in lyrics.lines() {
        let line = raw.trim();
        if with_chords && (chords::is_chord_line(line) || chords::is_tab_line(line)) {
            if let Some(a) = above.replace(raw.trim_end().to_string()) {
                pre.push(instrumental(a.trim().to_string()));
            }
            continue;
        }
        let section = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')).filter(|n| !n.contains(['[', ']']));
        if section.is_some() || line.is_empty() {
            // Acordes sem letra embaixo: introdução da próxima parte.
            if let Some(a) = above.take() {
                pre.push(instrumental(a.trim().to_string()));
            }
            flush(&label, &mut block, &mut slides);
            if let Some(name) = section {
                label = name.trim().to_string();
            }
            continue;
        }
        let mut rows = std::mem::take(&mut pre);
        let inline = if with_chords { chords::split_inline(raw.trim_end()) } else { None };
        let text = match (inline, above.take()) {
            (Some(r), a) => {
                if let Some(a) = a {
                    rows.push(instrumental(a.trim().to_string()));
                }
                let t = r.text.trim().to_string();
                rows.push(r);
                t
            }
            (None, Some(a)) => {
                rows.push(align(&a, raw));
                line.to_string()
            }
            (None, None) => {
                rows.push(ChordRow { chords: String::new(), text: line.to_string() });
                line.to_string()
            }
        };
        if text.is_empty() {
            // Linha só de acordes entre colchetes ("[D] [G]"): vira introdução.
            pre.extend(rows);
            continue;
        }
        block.push(Line { text, rows });
    }
    if let Some(a) = above.take() {
        pre.push(instrumental(a.trim().to_string()));
    }
    flush(&label, &mut block, &mut slides);
    // Cifra que sobrou no fim (final instrumental) vai no último slide.
    if !pre.is_empty() && pre.iter().any(|r| !r.chords.is_empty()) {
        if let Some(last) = slides.last_mut() {
            if last.chords.is_empty() {
                last.chords = last.text.lines().map(|t| ChordRow { chords: String::new(), text: t.to_string() }).collect();
            }
            last.chords.extend(pre);
        }
    }
    slides
}

/// Toda a cifra da música (para descobrir o tom).
pub fn all_rows(slides: &[Slide]) -> Vec<ChordRow> {
    slides.iter().flat_map(|s| s.chords.iter().cloned()).collect()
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
        assert!(s.iter().all(|s| s.chords.is_empty()), "sem cifra, sem linhas de acordes");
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

    #[test]
    fn chords_stay_off_the_screen() {
        let cifra = "Tom: D\n\n[Intro] D  G  A\n\n[Verso 1]\nD           G\nTe louvarei não importa o que aconteça\n   Bm        A\nmesmo sem entender\n\n[Coro]\n[D]Te lou[G]varei\nno vale ou no monte\nE|--2--3--|\n\n[Final] D G D";
        let s = to_slides(cifra, 4);
        let texts: Vec<_> = s.iter().map(|s| (s.label.as_str(), s.text.as_str())).collect();
        assert_eq!(
            texts,
            vec![
                ("Verso 1", "Te louvarei não importa o que aconteça\nmesmo sem entender"),
                ("Coro", "Te louvarei\nno vale ou no monte"),
            ]
        );
        let v = &s[0].chords;
        assert_eq!(v[0], ChordRow { chords: "Tom: D".into(), text: String::new() });
        assert_eq!(v[1].chords, "[Intro] D  G  A", "introdução antes do verso");
        assert_eq!(v[2], ChordRow { chords: "D           G".into(), text: "Te louvarei não importa o que aconteça".into() });
        assert_eq!(v[3], ChordRow { chords: "   Bm        A".into(), text: "mesmo sem entender".into() }, "posição do acorde fica");
        let c = &s[1].chords;
        assert_eq!(c[0], ChordRow { chords: "D     G".into(), text: "Te louvarei".into() });
        assert_eq!(c[1], ChordRow { chords: String::new(), text: "no vale ou no monte".into() });
        assert_eq!(c[2].chords, "E|--2--3--|", "tablatura fica na cifra");
        assert_eq!(c[3].chords, "[Final] D G D", "final vai no último slide");
        assert_eq!(chords::guess_key(&all_rows(&s)).as_deref(), Some("D"));
    }

    #[test]
    fn plain_text_keeps_every_line() {
        let s = text_slides("Culto às 19h\nE\nA ceia é domingo", 4);
        assert_eq!(s[0].text, "Culto às 19h\nE\nA ceia é domingo");
        assert!(s[0].chords.is_empty());
    }
}
