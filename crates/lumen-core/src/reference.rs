//! Referências bíblicas digitadas do jeito que se fala:
//! "sl 23 1", "jo 3:16", "1co 13", "1 samuel 3 1-10", "salmos 23.1-6".

use crate::bible::{book, Book, BOOKS};
use crate::text::fold;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Reference {
    pub book: u8,
    pub chapter: u16,
    pub verse_start: Option<u16>,
    pub verse_end: Option<u16>,
}

impl Reference {
    pub fn book_name(&self) -> &'static str {
        book(self.book).map(|b| b.name).unwrap_or("?")
    }

    /// "Salmos 23", "Salmos 23:1", "Salmos 23:1-6".
    pub fn display(&self) -> String {
        let mut s = format!("{} {}", self.book_name(), self.chapter);
        if let Some(a) = self.verse_start {
            s.push_str(&format!(":{a}"));
            if let Some(b) = self.verse_end.filter(|b| *b > a) {
                s.push_str(&format!("-{b}"));
            }
        }
        s
    }
}

pub fn find_book(query: &str) -> Option<&'static Book> {
    let raw = query.trim().to_lowercase();
    // "Jó" e "João" ficam iguais sem acento; com acento é Jó, sem acento é João.
    if raw == "jó" {
        return book(18);
    }
    let q: String = fold(&raw).chars().filter(|c| !c.is_whitespace() && *c != '.').collect();
    if q.is_empty() {
        return None;
    }
    if let Some(b) = BOOKS.iter().find(|b| b.abbrevs.contains(&q.as_str())) {
        return Some(b);
    }
    let key = |b: &Book| -> String { fold(b.name).chars().filter(|c| !c.is_whitespace()).collect() };
    if let Some(b) = BOOKS.iter().find(|b| key(b) == q) {
        return Some(b);
    }
    if q.chars().filter(|c| c.is_alphabetic()).count() >= 2 {
        return BOOKS.iter().find(|b| key(b).starts_with(&q));
    }
    None
}

pub fn parse(input: &str) -> crate::Result<Reference> {
    let bad = || crate::Error::BadReference(input.to_string());
    let s = input.trim().to_lowercase();
    let chars: Vec<char> = s.chars().collect();
    let mut i = 0;
    let mut name = String::new();

    // Número do livro: "1co", "1 co", "2 samuel".
    if let Some(&c) = chars.first() {
        if ('1'..='3').contains(&c) {
            let mut j = 1;
            while j < chars.len() && chars[j].is_whitespace() {
                j += 1;
            }
            if j < chars.len() && chars[j].is_alphabetic() {
                name.push(c);
                i = j;
            }
        }
    }
    // Nome do livro: letras, podendo ter espaços ("1 samuel", "cantares de salomao").
    while i < chars.len() && (chars[i].is_alphabetic() || chars[i] == '.' || chars[i].is_whitespace()) {
        // Espaço só conta se vier mais letra depois.
        if chars[i].is_whitespace() {
            let next = chars[i..].iter().find(|c| !c.is_whitespace());
            if !next.is_some_and(|c| c.is_alphabetic()) {
                break;
            }
        }
        name.push(chars[i]);
        i += 1;
    }
    let found = find_book(&name).ok_or_else(bad)?;

    // Números: capítulo, versículo inicial, versículo final.
    let rest: String = chars[i..].iter().collect();
    let mut nums: Vec<u16> = Vec::new();
    let mut has_range = false;
    let mut cur = String::new();
    for c in rest.chars() {
        if c.is_ascii_digit() {
            cur.push(c);
        } else {
            if !cur.is_empty() {
                nums.push(cur.parse().map_err(|_| bad())?);
                cur.clear();
            }
            if c == '-' && nums.len() == 2 {
                has_range = true;
            }
        }
    }
    if !cur.is_empty() {
        nums.push(cur.parse().map_err(|_| bad())?);
    }

    let chapter = *nums.first().unwrap_or(&1);
    if chapter == 0 {
        return Err(bad());
    }
    let verse_start = nums.get(1).copied().filter(|v| *v > 0);
    let verse_end = if verse_start.is_some() && (has_range || nums.len() >= 3) {
        nums.get(2).copied()
    } else {
        None
    };
    Ok(Reference { book: found.number, chapter, verse_start, verse_end })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r(s: &str) -> (u8, u16, Option<u16>, Option<u16>) {
        let x = parse(s).unwrap_or_else(|e| panic!("{s}: {e}"));
        (x.book, x.chapter, x.verse_start, x.verse_end)
    }

    #[test]
    fn display_reads_back() {
        // O núcleo guarda "João 3|ARC" nos itens e lê de volta para continuar a leitura.
        for b in 1..=66u8 {
            let r = Reference { book: b, chapter: 2, verse_start: None, verse_end: None };
            assert_eq!(parse(&r.display()).map(|x| (x.book, x.chapter)).ok(), Some((b, 2)), "{}", r.display());
        }
    }

    #[test]
    fn common_forms() {
        assert_eq!(r("sl 23 1"), (19, 23, Some(1), None));
        assert_eq!(r("jo 3:16"), (43, 3, Some(16), None));
        assert_eq!(r("João 3.16-21"), (43, 3, Some(16), Some(21)));
        assert_eq!(r("1co 13"), (46, 13, None, None));
        assert_eq!(r("1 co 13 4-7"), (46, 13, Some(4), Some(7)));
        assert_eq!(r("2 samuel 7 12"), (10, 7, Some(12), None));
        assert_eq!(r("salmos 23"), (19, 23, None, None));
        assert_eq!(r("gen 1 1"), (1, 1, Some(1), None));
        assert_eq!(r("Êxodo 20"), (2, 20, None, None));
        assert_eq!(r("apo 21 4"), (66, 21, Some(4), None));
        assert_eq!(r("jó 1 21"), (18, 1, Some(21), None));
        assert_eq!(r("sl23"), (19, 23, None, None));
    }

    #[test]
    fn display() {
        assert_eq!(parse("sl 23 1-6").unwrap().display(), "Salmos 23:1-6");
        assert_eq!(parse("1co 13").unwrap().display(), "1 Coríntios 13");
    }

    #[test]
    fn invalid() {
        assert!(parse("xyz 1 1").is_err());
        assert!(parse("").is_err());
    }
}

/// Capítulo inteiro da referência (para o operador escolher), com os
/// versículos pedidos marcados. Usado pela tela da Bíblia e pelo celular.
#[derive(Debug, Clone, Serialize)]
pub struct Lookup {
    pub display: String,
    pub book: u8,
    pub book_name: String,
    pub chapter: u16,
    pub chapters: u16,
    pub verse_start: Option<u16>,
    pub verse_end: Option<u16>,
    pub verses: Vec<crate::Verse>,
}

pub fn lookup(db: &crate::Db, reference: &str, version: &str) -> crate::Result<Lookup> {
    let r = parse(reference)?;
    let chapter_ref = Reference { verse_start: None, verse_end: None, ..r };
    Ok(Lookup {
        display: r.display(),
        book: r.book,
        book_name: r.book_name().to_string(),
        chapter: r.chapter,
        chapters: db.chapter_count(version, r.book)?,
        verse_start: r.verse_start,
        verse_end: r.verse_end,
        verses: db.verses(version, &chapter_ref)?,
    })
}
