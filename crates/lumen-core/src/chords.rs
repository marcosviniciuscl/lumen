//! Cifras: acordes na linha de cima da letra (como nos sites de cifra) ou
//! entre colchetes no meio da letra (`[D]Te lou[G]varei`, formato ChordPro).
//!
//! ```text
//! [Verso 1]
//! D           G
//! Te louvarei não importa o que aconteça
//! [Intro] D  G  A        <- seção com acordes: só aparece na cifra
//! E|--2--3--|            <- tablatura: só aparece na cifra
//! ```
//!
//! O telão mostra só a letra. A cifra fica em cada slide (`Slide::chords`) e
//! pode ser transposta para o tom do culto.

use serde::{Deserialize, Serialize};

/// Uma linha da cifra: acordes posicionados sobre a letra. Linha só de
/// acordes (introdução, solo) ou tablatura tem `text` vazio.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct ChordRow {
    #[serde(default)]
    pub chords: String,
    #[serde(default)]
    pub text: String,
}

const SHARPS: [&str; 12] = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];
const FLATS: [&str; 12] = ["C", "Db", "D", "Eb", "E", "F", "Gb", "G", "Ab", "A", "Bb", "B"];

/// Nota (`C`, `F#`, `Bb`…) no começo do texto: (semitom 0–11, bytes lidos).
fn note(s: &str) -> Option<(i32, usize)> {
    let base = match s.as_bytes().first()? {
        b'C' => 0,
        b'D' => 2,
        b'E' => 4,
        b'F' => 5,
        b'G' => 7,
        b'A' => 9,
        b'B' => 11,
        _ => return None,
    };
    match s.as_bytes().get(1) {
        Some(b'#') => Some(((base + 1) % 12, 2)),
        Some(b'b') => Some(((base + 11) % 12, 2)),
        _ => Some((base, 1)),
    }
}

/// Pedaços que podem vir depois da nota: `m7`, `maj7`, `7M`, `sus4`,
/// `add9`, `(b5)`, `º`, `/B`…
const SUFFIXES: [&str; 19] = ["maj", "min", "dim", "aug", "sus", "add", "m", "M", "º", "°", "ø", "+", "-", "(", ")", "#", "b", ",", "/"];

/// O texto é um acorde (`D`, `F#m7(b5)`, `G/B`, `A7M`, `Cadd9`)?
pub fn is_chord(s: &str) -> bool {
    let Some((_, mut i)) = note(s) else { return false };
    let b = s.as_bytes();
    while i < s.len() {
        let rest = &s[i..];
        if b[i].is_ascii_digit() {
            i += 1;
            continue;
        }
        // Baixo: G/B, D/F#.
        if let Some(r) = rest.strip_prefix('/') {
            if let Some((_, n)) = note(r) {
                i += 1 + n;
                continue;
            }
        }
        match SUFFIXES.iter().find(|p| rest.starts_with(**p)) {
            Some(p) => i += p.len(),
            None => return false,
        }
    }
    true
}

/// Enfeites que aparecem nas linhas de acordes: `|`, `%`, `x2`, `(2x)`, `N.C.`…
fn is_decoration(t: &str) -> bool {
    let t = t.trim_matches(|c| c == '(' || c == ')');
    t.is_empty()
        || t.chars().all(|c| matches!(c, '|' | '%' | '-' | '/' | '.' | '~' | '*'))
        || t.eq_ignore_ascii_case("n.c.")
        || t.eq_ignore_ascii_case("nc")
        || (t.len() <= 3 && (t.starts_with(['x', 'X']) || t.ends_with(['x', 'X'])) && t.chars().filter(|c| c.is_ascii_digit()).count() >= 1)
}

fn chord_token(t: &str) -> bool {
    is_chord(t) || is_chord(t.trim_start_matches('(').trim_end_matches(')'))
}

/// Linha só de acordes? Pode começar com um rótulo (`Intro:`, `[Solo]`, `Tom:`).
pub fn is_chord_line(line: &str) -> bool {
    // Rótulo entre colchetes pode ter espaços: "[Primeira Parte] D G".
    let line = match line.trim_start().strip_prefix('[').and_then(|l| l.split_once(']')) {
        Some((label, rest)) if !label.contains('[') => rest,
        _ => line,
    };
    let mut tokens = line.split_whitespace().peekable();
    if tokens.peek().is_some_and(|first| first.ends_with(':')) {
        tokens.next();
    }
    let mut chords = 0;
    for t in tokens {
        if chord_token(t) {
            chords += 1;
        } else if !is_decoration(t) {
            return false;
        }
    }
    chords > 0
}

/// Tablatura (`E|--3--5--|`): fica na cifra, nunca no telão.
pub fn is_tab_line(line: &str) -> bool {
    let t = line.trim();
    let mut parts = t.splitn(2, '|');
    let (Some(head), Some(body)) = (parts.next(), parts.next()) else { return false };
    head.len() <= 2
        && head.chars().all(|c| c.is_ascii_alphabetic() || c == '#')
        && body.len() >= 4
        && body.chars().filter(|c| *c == '-').count() * 2 >= body.len()
}

/// Letra com acordes entre colchetes (`[D]Te lou[G]varei`): devolve a
/// linha de acordes posicionados e a letra limpa. `None` se não houver.
pub fn split_inline(line: &str) -> Option<ChordRow> {
    if !line.contains('[') {
        return None;
    }
    let mut text = String::new();
    let mut chords: Vec<(usize, String)> = Vec::new();
    let mut rest = line;
    while let Some(open) = rest.find('[') {
        let Some(close) = rest[open..].find(']') else { break };
        let inner = &rest[open + 1..open + close];
        text.push_str(&rest[..open]);
        if is_chord(inner.trim()) {
            chords.push((text.chars().count(), inner.trim().to_string()));
        } else {
            // Colchete que não é acorde fica como está.
            text.push_str(&rest[open..=open + close]);
        }
        rest = &rest[open + close + 1..];
    }
    text.push_str(rest);
    if chords.is_empty() {
        return None;
    }
    Some(ChordRow { chords: place(&chords), text: text.trim_end().to_string() })
}

/// Monta a linha de acordes com cada um na sua coluna (sem encostar).
fn place(chords: &[(usize, String)]) -> String {
    let mut out = String::new();
    let mut col = 0;
    for (at, c) in chords {
        let at = if out.is_empty() { *at } else { (*at).max(col + 1) };
        out.push_str(&" ".repeat(at - col));
        out.push_str(c);
        col = at + c.chars().count();
    }
    out
}

/// Tom (`D`, `Bm`, `F#`) → semitom da tônica.
pub fn key_root(key: &str) -> Option<i32> {
    note(key.trim()).map(|(n, _)| n)
}

/// Semitons para ir de um tom ao outro (0 se algum for desconhecido).
pub fn semitones(from: &str, to: &str) -> i32 {
    match (key_root(from), key_root(to)) {
        (Some(a), Some(b)) => (b - a).rem_euclid(12),
        _ => 0,
    }
}

/// O tom se escreve com bemóis (F, Bb, Eb, Dm, Gm…)?
pub fn uses_flats(key: &str) -> bool {
    let k = key.trim();
    let Some((root, n)) = note(k) else { return false };
    match k.as_bytes().get(1) {
        Some(b'b') => return true,
        Some(b'#') => return false,
        _ => {}
    }
    let rest = &k[n..];
    if rest.starts_with('m') && !rest.starts_with("maj") {
        matches!(root, 0 | 2 | 5 | 7) // Cm, Dm, Fm, Gm
    } else {
        root == 5 // F
    }
}

/// Tom provável pela cifra: o primeiro acorde (`Bm` → "Bm", `D/F#` → "D").
pub fn guess_key(rows: &[ChordRow]) -> Option<String> {
    let first = rows.iter().filter(|r| !is_tab_line(&r.chords)).flat_map(|r| r.chords.split_whitespace()).find(|t| chord_token(t))?;
    let c = first.trim_matches(|c| c == '(' || c == ')');
    let (_, n) = note(c)?;
    let minor = c[n..].starts_with('m') && !c[n..].starts_with("maj");
    Some(format!("{}{}", &c[..n], if minor { "m" } else { "" }))
}

fn name(n: i32, flats: bool) -> &'static str {
    let n = n.rem_euclid(12) as usize;
    if flats { FLATS[n] } else { SHARPS[n] }
}

/// Um acorde em outro tom: `transpose_chord("F#m7", 2, false) == "G#m7"`.
pub fn transpose_chord(chord: &str, semis: i32, flats: bool) -> String {
    let (open, inner, close) = {
        let o = chord.len() - chord.trim_start_matches('(').len();
        let c = chord.len() - chord.trim_end_matches(')').len();
        if o > 0 && c > 0 && is_chord(&chord[o..chord.len() - c]) {
            (&chord[..o], &chord[o..chord.len() - c], &chord[chord.len() - c..])
        } else {
            ("", chord, "")
        }
    };
    let Some((root, n)) = note(inner) else { return chord.to_string() };
    let mut out = format!("{open}{}", name(root + semis, flats));
    let rest = &inner[n..];
    // Baixo depois da barra (a barra de "7/9" não tem nota).
    match rest.rfind('/').and_then(|p| note(&rest[p + 1..]).map(|b| (p, b))) {
        Some((p, (bass, bn))) => {
            out.push_str(&rest[..=p]);
            out.push_str(name(bass + semis, flats));
            out.push_str(&rest[p + 1 + bn..]);
        }
        None => out.push_str(rest),
    }
    out.push_str(close);
    out
}

/// Uma linha de acordes em outro tom, mantendo cada acorde na sua coluna
/// (empurra o seguinte se o nome ficou maior). Rótulos e enfeites ficam.
pub fn transpose_line(line: &str, semis: i32, flats: bool) -> String {
    if semis.rem_euclid(12) == 0 {
        return line.to_string();
    }
    let mut tokens: Vec<(usize, String)> = Vec::new();
    let mut cur: Option<(usize, String)> = None;
    for (col, ch) in line.chars().enumerate() {
        if ch.is_whitespace() {
            if let Some(t) = cur.take() {
                tokens.push(t);
            }
        } else {
            cur.get_or_insert_with(|| (col, String::new())).1.push(ch);
        }
    }
    tokens.extend(cur);
    let moved: Vec<(usize, String)> = tokens
        .into_iter()
        .map(|(at, t)| if chord_token(&t) { (at, transpose_chord(&t, semis, flats)) } else { (at, t) })
        .collect();
    place(&moved)
}

/// Cifra inteira de um slide em outro tom (tablaturas não mudam).
pub fn transpose_rows(rows: &[ChordRow], semis: i32, flats: bool) -> Vec<ChordRow> {
    rows.iter()
        .map(|r| ChordRow {
            chords: if is_tab_line(&r.chords) { r.chords.clone() } else { transpose_line(&r.chords, semis, flats) },
            text: r.text.clone(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognizes_chords_and_not_words() {
        for c in ["D", "F#m7(b5)", "G/B", "A7M", "Cadd9", "Bbm", "E7(9)", "C°", "Asus4", "D/F#", "G7/9", "Em7", "A2", "C#m"] {
            assert!(is_chord(c), "{c}");
        }
        for w in ["Cada", "Amém", "Ele", "Deus", "Bom", "Grande", "Add", "Fé", "c", "Te", "Ao"] {
            assert!(!is_chord(w), "{w}");
        }
        assert!(is_chord_line("D           G"));
        assert!(is_chord_line("Intro: D  G  A  (2x)"));
        assert!(is_chord_line("[Solo] Em  C  G  D |"));
        assert!(is_chord_line("[Primeira Parte] D  G"));
        assert!(!is_chord_line("[Coro]"));
        assert!(!is_chord_line("[D]"));
        assert!(is_chord_line("Tom: D"));
        assert!(!is_chord_line("Te louvarei não importa o que aconteça"));
        assert!(!is_chord_line("E a tua graça"));
        assert!(is_tab_line("E|--3--5--7--|"));
        assert!(!is_tab_line("Sim | não"));
    }

    #[test]
    fn inline_chords_become_a_line_above() {
        let r = split_inline("[D]Te lou[G]varei").unwrap();
        assert_eq!(r.text, "Te louvarei");
        assert_eq!(r.chords, "D     G");
        assert!(split_inline("Sem acordes").is_none());
    }

    #[test]
    fn transposes_keeping_columns() {
        assert_eq!(transpose_chord("D", 2, false), "E");
        assert_eq!(transpose_chord("F#m7(b5)", 2, false), "G#m7(b5)");
        assert_eq!(transpose_chord("G/B", 3, true), "Bb/D");
        assert_eq!(transpose_chord("G7/9", 2, false), "A7/9");
        assert_eq!(transpose_chord("(A7)", 1, true), "(Bb7)");
        assert_eq!(transpose_line("D  E  A", 2, false), "E  F# B", "empurra o B uma coluna");
        assert_eq!(transpose_line("Intro: D G", 2, false), "Intro: E A");
        assert_eq!(semitones("D", "E"), 2);
        assert_eq!(semitones("E", "D"), 10);
        assert!(uses_flats("F") && uses_flats("Bb") && uses_flats("Dm") && !uses_flats("D") && !uses_flats("Em"));
        let back = transpose_line(&transpose_line("D  E  A", 2, false), 10, false);
        assert_eq!(back.split_whitespace().collect::<Vec<_>>(), ["D", "E", "A"]);
    }
}
