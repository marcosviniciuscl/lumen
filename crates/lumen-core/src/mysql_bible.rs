//! Leitor de Bíblias em dump MySQL no modelo bem comum em sites e projetos
//! brasileiros (ex.: `biblia_13V.sql`):
//!
//! ```sql
//! CREATE TABLE `versoes`    (vrs_id, vrs_nome);
//! CREATE TABLE `livros`     (liv_id, liv_tes_id, liv_posicao, liv_nome, liv_abreviado);
//! CREATE TABLE `versiculos` (ver_id, ver_vrs_id, ver_liv_id, ver_capitulo, ver_versiculo, ver_texto);
//! ```
//!
//! O arquivo não é executado: só lemos os `INSERT ... VALUES (...)` de
//! `versoes` e `versiculos`, então nada no arquivo roda no banco do Lumen.
//! `ver_liv_id` vai de 1 (Gênesis) a 66 (Apocalipse), na mesma ordem do Lumen.

use std::collections::BTreeMap;

use crate::{Error, Result};

pub struct ParsedVersion {
    pub id: u32,
    pub abbrev: String,
    pub name: String,
    pub verses: Vec<(u8, u16, u16, String)>,
}

/// Valor de uma tupla SQL: número ou texto.
#[derive(Debug, PartialEq)]
enum Val {
    Num(i64),
    Text(String),
}

/// Lê as tuplas de uma linha `INSERT INTO ... VALUES (..),(..);`.
fn tuples(values: &str, mut each: impl FnMut(Vec<Val>)) {
    let mut chars = values.chars().peekable();
    loop {
        // procura o próximo '('
        match chars.next() {
            Some('(') => {}
            Some(_) => continue,
            None => return,
        }
        let mut row = Vec::new();
        loop {
            while chars.peek().is_some_and(|c| c.is_whitespace() || *c == ',') {
                chars.next();
            }
            match chars.peek() {
                Some('\'') => {
                    chars.next();
                    let mut s = String::new();
                    while let Some(c) = chars.next() {
                        match c {
                            '\\' => match chars.next() {
                                Some('n') => s.push('\n'),
                                Some('r') => {}
                                Some('t') => s.push(' '),
                                Some('0') => {}
                                Some(o) => s.push(o),
                                None => break,
                            },
                            '\'' if chars.peek() == Some(&'\'') => {
                                chars.next();
                                s.push('\'');
                            }
                            '\'' => break,
                            c => s.push(c),
                        }
                    }
                    row.push(Val::Text(s));
                }
                Some(')') => {
                    chars.next();
                    break;
                }
                Some(_) => {
                    let mut n = String::new();
                    while chars.peek().is_some_and(|c| *c != ',' && *c != ')') {
                        n.push(chars.next().unwrap());
                    }
                    row.push(Val::Num(n.trim().parse().unwrap_or(0)));
                }
                None => return,
            }
        }
        each(row);
    }
}

/// Tira marcações HTML: `<n>…</n>` são notas de rodapé (somem com o
/// conteúdo); `<J>` (palavras de Jesus), `<em>`, `<i>`, `<br/>`… somem só as
/// marcas.
fn strip_tags(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(i) = rest.find('<') {
        out.push_str(&rest[..i]);
        let after = &rest[i..];
        let Some(j) = after.find('>') else {
            out.push_str(after);
            return out;
        };
        let tag = &after[1..j];
        rest = &after[j + 1..];
        if tag == "n" {
            rest = rest.find("</n>").map(|k| &rest[k + 4..]).unwrap_or("");
        } else if tag.starts_with("br") {
            out.push(' ');
        }
    }
    out.push_str(rest);
    out
}

/// Limpa o texto: tira marcações, quebras de linha e espaços repetidos, troca
/// as aspas ´…` por “…” e o travessão de diálogo (" - ") pelo tipográfico.
fn clean(text: &str) -> String {
    let text = strip_tags(text).replace('´', "“").replace('`', "”");
    let joined = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let joined = joined.replace("“ ", "“").replace(" ”", "”");
    let out = joined.replace(" - ", " — ");
    out.strip_prefix("- ").map(|r| format!("— {r}")).unwrap_or(out)
}

/// Sigla e nome bonito para os nomes de versão mais comuns.
pub fn abbrev_for(raw_name: &str) -> (String, String) {
    // "1993 - Almeida Revisada e Atualizada" → ano 1993, nome "Almeida Revisada e Atualizada"
    let (year, name) = match raw_name.split_once(" - ") {
        Some((y, n)) if y.trim().chars().all(|c| c.is_ascii_digit()) => (Some(y.trim()), n.trim()),
        _ => (None, raw_name.trim()),
    };
    let name = name.replace("Aualizada", "Atualizada");
    let lower = name.to_lowercase();
    let known = [
        ("nova almeida atualizada", "NAA"),
        ("almeida revisada e atualizada", "ARA"),
        ("almeida revisada e corrigida", "ARC"),
        ("almeida corrigida fiel", "ACF"),
        ("nova tradução na linguagem de hoje", "NTLH"),
        ("nova versão internacional", "NVI"),
        ("nova versão transformadora", "NVT"),
        ("almeida antiga", "AA"),
        ("almeida recebida", "AR"),
        ("king james atualizada", "KJA"),
        ("basic english bible", "BBE"),
        ("new international version", "NIV"),
        ("american standard version", "ASV"),
        ("king james version", "KJV"),
    ];
    let mut abbrev = known
        .iter()
        .find(|(k, _)| lower == *k)
        .map(|(_, a)| a.to_string())
        .unwrap_or_else(|| {
            name.split_whitespace()
                .filter(|w| w.len() > 2)
                .filter_map(|w| w.chars().next())
                .collect::<String>()
                .to_uppercase()
        });
    let shown = match year {
        Some(y) => format!("{name} ({y})"),
        None => name.to_string(),
    };
    // A ARC de 2009 é outra revisão: sigla própria para não substituir a de 1969.
    if abbrev == "ARC" && year == Some("2009") {
        abbrev = "ARC09".into();
    }
    (abbrev, shown)
}

pub fn looks_like_mysql_bible(data: &str) -> bool {
    data.contains("INSERT INTO `versiculos`") && data.contains("INSERT INTO `versoes`")
}

pub fn parse(data: &str) -> Result<Vec<ParsedVersion>> {
    let mut names: BTreeMap<u32, String> = BTreeMap::new();
    let mut verses: BTreeMap<u32, Vec<(u8, u16, u16, String)>> = BTreeMap::new();
    for line in data.lines() {
        if let Some(rest) = line.strip_prefix("INSERT INTO `versoes` VALUES") {
            tuples(rest, |row| {
                if let [Val::Num(id), Val::Text(name), ..] = row.as_slice() {
                    names.insert(*id as u32, name.clone());
                }
            });
        } else if let Some(rest) = line.strip_prefix("INSERT INTO `versiculos` VALUES") {
            tuples(rest, |row| {
                if let [Val::Num(_), Val::Num(vrs), Val::Num(liv), Val::Num(cap), Val::Num(ver), Val::Text(t)] =
                    row.as_slice()
                {
                    if (1..=66).contains(liv) {
                        verses.entry(*vrs as u32).or_default().push((*liv as u8, *cap as u16, *ver as u16, clean(t)));
                    }
                }
            });
        }
    }
    if verses.is_empty() {
        return Err(Error::Invalid("nenhum versículo encontrado (esperada a tabela `versiculos`)".into()));
    }
    let mut out = Vec::new();
    let mut used = std::collections::HashSet::new();
    for (id, v) in verses {
        let raw = names.get(&id).cloned().unwrap_or_else(|| format!("Versão {id}"));
        let (mut abbrev, name) = abbrev_for(&raw);
        if abbrev.is_empty() || !used.insert(abbrev.clone()) {
            abbrev = format!("{abbrev}{id}");
            used.insert(abbrev.clone());
        }
        out.push(ParsedVersion { id, abbrev, name, verses: v });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "INSERT INTO `versoes` VALUES (1,'1993 - Almeida Revisada e Atualizada'),(5,'2000 - Nova Tradução na Linguagem de Hoje'),(4,'2017 - Nova Almeida Aualizada');\r\n\
INSERT INTO `versiculos` VALUES (1,1,1,1,1,'No princípio, criou Deus os céus e a terra.'),(2,1,43,3,16,'Porque Deus amou o mundo de tal maneira'),(3,5,1,1,3,'Então Deus disse:\\n  -  Que haja luz!\\n E a luz começou a existir.'),(4,5,1,1,4,'Disse: \\\"vem\\\" e o d\\'Ele'),(5,4,1,1,1,'');\r\n";

    #[test]
    fn reads_versions_and_verses() {
        let v = parse(SAMPLE).unwrap();
        assert_eq!(v.len(), 3);
        assert_eq!(v[0].abbrev, "ARA");
        assert_eq!(v[0].name, "Almeida Revisada e Atualizada (1993)");
        assert_eq!(v[0].verses[1], (43, 3, 16, "Porque Deus amou o mundo de tal maneira".into()));
        let ntlh = v.iter().find(|x| x.abbrev == "NTLH").unwrap();
        assert_eq!(ntlh.verses[0].3, "Então Deus disse: — Que haja luz! E a luz começou a existir.");
        assert_eq!(ntlh.verses[1].3, "Disse: \"vem\" e o d'Ele");
        assert_eq!(v.iter().find(|x| x.id == 4).unwrap().name, "Nova Almeida Atualizada (2017)");
    }

    #[test]
    fn cleans_markup() {
        assert_eq!(clean("<J>Porque</J> <J>Deus amou</J>"), "Porque Deus amou");
        assert_eq!(clean("streams <n>Or [mist]</n> came up"), "streams came up");
        assert_eq!(clean("chamou à luz ´dia` e<br/>às <em>trevas</em>"), "chamou à luz “dia” e às trevas");
    }

    #[test]
    fn arc_2009_gets_its_own_abbrev() {
        assert_eq!(abbrev_for("1969 - Almeida Revisada e Corrigida").0, "ARC");
        assert_eq!(abbrev_for("2009 - Almeida Revisada e Corrigida").0, "ARC09");
        assert_eq!(abbrev_for("Minha Versão Especial").0, "MVE");
    }

    /// Roda com o arquivo real se ele estiver na raiz do projeto.
    #[test]
    fn real_file_if_present() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../biblia_13V.sql");
        let Ok(data) = std::fs::read_to_string(path) else { return };
        let v = parse(&data).unwrap();
        assert_eq!(v.len(), 13);
        for x in &v {
            assert!(x.verses.len() > 31_000, "{} {}", x.abbrev, x.verses.len());
            eprintln!("{:6} {:45} {}", x.abbrev, x.name, x.verses.len());
        }
        let mut db = crate::Db::open_in_memory().unwrap();
        let r = crate::reference::parse("jo 3 16").unwrap();
        for x in &v {
            db.import_verses(&x.abbrev, &x.name, "", false, &x.verses).unwrap();
            let t = &db.verses(&x.abbrev, &r).unwrap()[0].text;
            eprintln!("{:6} Jo 3:16 {}", x.abbrev, t.chars().take(70).collect::<String>());
        }
        assert_eq!(db.bible_versions().unwrap().len(), 13);
    }
}
