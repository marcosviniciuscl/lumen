//! Bíblias de licença livre que vêm dentro do programa e são instaladas no
//! banco na primeira vez que o Lumen abre. Veja `assets/bibles/LEIA-ME.md`.

use std::io::Read;

use flate2::read::GzDecoder;

use crate::db::Db;
use crate::Result;

pub struct BuiltinBible {
    pub abbrev: &'static str,
    pub name: &'static str,
    pub copyright: &'static str,
    data: &'static [u8],
}

pub const BUILTIN_BIBLES: &[BuiltinBible] = &[
    BuiltinBible {
        abbrev: "BLIVRE",
        name: "Bíblia Livre",
        copyright: "Bíblia Livre (BLIVRE), © 2018 Diego Santos, Mario Sérgio e Marco Teles. Licença CC BY 4.0 Brasil.",
        data: include_bytes!("../assets/bibles/blivre.tsv.gz"),
    },
    BuiltinBible {
        abbrev: "NBV",
        name: "Nova Bíblia Viva",
        copyright: "Biblica® Open Nova Bíblia Viva 2007, © 2007, 2010 Biblica, Inc. Licença CC BY-SA 4.0. Original grátis em biblica.com e open.bible.",
        data: include_bytes!("../assets/bibles/nbv.tsv.gz"),
    },
    BuiltinBible {
        abbrev: "BPM",
        name: "Bíblia Portuguesa Mundial",
        copyright: "Bíblia Portuguesa Mundial, domínio público.",
        data: include_bytes!("../assets/bibles/bpm.tsv.gz"),
    },
];

impl BuiltinBible {
    /// Versículos como (livro, capítulo, versículo, texto).
    pub fn verses(&self) -> Result<Vec<(u8, u16, u16, String)>> {
        let mut text = String::new();
        GzDecoder::new(self.data)
            .read_to_string(&mut text)
            .map_err(|e| crate::Error::Invalid(format!("Bíblia {} corrompida: {e}", self.abbrev)))?;
        let mut out = Vec::with_capacity(31_200);
        for line in text.lines() {
            let mut p = line.splitn(4, '\t');
            let (Some(b), Some(c), Some(v), Some(t)) = (p.next(), p.next(), p.next(), p.next()) else { continue };
            let (Ok(b), Ok(c), Ok(v)) = (b.parse(), c.parse(), v.parse()) else { continue };
            out.push((b, c, v, t.to_string()));
        }
        Ok(out)
    }
}

/// Instala as Bíblias embutidas que ainda não estão no banco (nem foram
/// removidas pelo usuário). Devolve as siglas instaladas agora.
pub fn install_missing(db: &mut Db) -> Result<Vec<&'static str>> {
    let mut done = Vec::new();
    for b in BUILTIN_BIBLES {
        if db.has_bible(b.abbrev)? || db.builtin_removed(b.abbrev)? {
            continue;
        }
        let verses = b.verses()?;
        db.import_verses(b.abbrev, b.name, b.copyright, true, &verses)?;
        done.push(b.abbrev);
    }
    Ok(done)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::reference::parse as parse_reference;

    #[test]
    fn all_builtin_bibles_are_complete() {
        for b in BUILTIN_BIBLES {
            let v = b.verses().unwrap();
            assert!(v.len() > 31_000, "{} tem {} versículos", b.abbrev, v.len());
            assert_eq!(v.iter().map(|x| x.0).max(), Some(66), "{}", b.abbrev);
        }
    }

    #[test]
    fn installs_once_and_respects_removal() {
        let mut db = Db::open_in_memory().unwrap();
        assert_eq!(install_missing(&mut db).unwrap().len(), BUILTIN_BIBLES.len());
        assert!(install_missing(&mut db).unwrap().is_empty());
        let r = parse_reference("jo 3 16").unwrap();
        let v = db.verses("NBV", &r).unwrap();
        assert!(v[0].text.contains("amou tanto o mundo"));
        let list = db.bible_versions().unwrap();
        assert!(list.iter().all(|x| x.builtin && !x.copyright.is_empty()));

        db.delete_bible("BPM").unwrap();
        assert!(install_missing(&mut db).unwrap().is_empty(), "não reinstala o que o usuário removeu");
    }
}
