//! Livros da Bíblia (cânon protestante, 66 livros) e importação de versões.
//!
//! O Lumen não traz texto bíblico embutido: as traduções modernas têm direitos
//! autorais. A igreja importa as versões que tem licença para usar.

use serde::Deserialize;

pub struct Book {
    /// 1..=66
    pub number: u8,
    pub name: &'static str,
    /// Abreviações aceitas na busca (sem acento, minúsculas).
    pub abbrevs: &'static [&'static str],
}

macro_rules! books {
    ($( $n:literal $name:literal [$($a:literal),*] ),* $(,)?) => {
        pub const BOOKS: &[Book] = &[ $( Book { number: $n, name: $name, abbrevs: &[$($a),*] } ),* ];
    };
}

books! {
    1 "Gênesis" ["gn","gen"], 2 "Êxodo" ["ex","exo"], 3 "Levítico" ["lv","lev"],
    4 "Números" ["nm","num"], 5 "Deuteronômio" ["dt","deut"], 6 "Josué" ["js","jos"],
    7 "Juízes" ["jz","juiz"], 8 "Rute" ["rt"], 9 "1 Samuel" ["1sm","1sam"],
    10 "2 Samuel" ["2sm","2sam"], 11 "1 Reis" ["1rs","1re"], 12 "2 Reis" ["2rs","2re"],
    13 "1 Crônicas" ["1cr","1cro"], 14 "2 Crônicas" ["2cr","2cro"], 15 "Esdras" ["ed","esd"],
    16 "Neemias" ["ne","nee"], 17 "Ester" ["et","est"], 18 "Jó" ["job"],
    19 "Salmos" ["sl","sal","salmo"], 20 "Provérbios" ["pv","pr","prov"], 21 "Eclesiastes" ["ec","ecl"],
    22 "Cânticos" ["ct","cant","cantares"], 23 "Isaías" ["is","isa"], 24 "Jeremias" ["jr","jer"],
    25 "Lamentações" ["lm","lam"], 26 "Ezequiel" ["ez","eze"], 27 "Daniel" ["dn","dan"],
    28 "Oseias" ["os"], 29 "Joel" ["jl"], 30 "Amós" ["am"],
    31 "Obadias" ["ob","obd"], 32 "Jonas" ["jn","jon"], 33 "Miqueias" ["mq","miq"],
    34 "Naum" ["na","nau"], 35 "Habacuque" ["hc","hab"], 36 "Sofonias" ["sf","sof"],
    37 "Ageu" ["ag"], 38 "Zacarias" ["zc","zac"], 39 "Malaquias" ["ml","mal"],
    40 "Mateus" ["mt","mat"], 41 "Marcos" ["mc","mar"], 42 "Lucas" ["lc","luc"],
    43 "João" ["jo","joao"], 44 "Atos" ["at"], 45 "Romanos" ["rm","rom"],
    46 "1 Coríntios" ["1co","1cor"], 47 "2 Coríntios" ["2co","2cor"], 48 "Gálatas" ["gl","gal"],
    49 "Efésios" ["ef","efe"], 50 "Filipenses" ["fp","fl","fil"], 51 "Colossenses" ["cl","col"],
    52 "1 Tessalonicenses" ["1ts","1tes"], 53 "2 Tessalonicenses" ["2ts","2tes"], 54 "1 Timóteo" ["1tm","1tim"],
    55 "2 Timóteo" ["2tm","2tim"], 56 "Tito" ["tt","tit"], 57 "Filemom" ["fm","flm"],
    58 "Hebreus" ["hb","heb"], 59 "Tiago" ["tg","tia"], 60 "1 Pedro" ["1pe","1ped"],
    61 "2 Pedro" ["2pe","2ped"], 62 "1 João" ["1jo","1joao"], 63 "2 João" ["2jo","2joao"],
    64 "3 João" ["3jo","3joao"], 65 "Judas" ["jd","jud"], 66 "Apocalipse" ["ap","apoc"],
}

pub fn book(number: u8) -> Option<&'static Book> {
    BOOKS.get(number.checked_sub(1)? as usize)
}

/// Formato JSON amplamente usado por projetos de Bíblia em português:
/// `[{"abbrev": "gn", "name": "Gênesis", "chapters": [["v1", "v2"], ...]}, ...]`
/// com os 66 livros na ordem canônica.
#[derive(Deserialize)]
pub struct JsonBook {
    #[serde(default)]
    pub name: Option<String>,
    pub chapters: Vec<Vec<String>>,
}

pub fn parse_json_bible(data: &str) -> crate::Result<Vec<JsonBook>> {
    // Alguns arquivos começam com BOM.
    let data = data.trim_start_matches('\u{feff}');
    let books: Vec<JsonBook> = serde_json::from_str(data)?;
    if books.len() != 66 {
        return Err(crate::Error::Invalid(format!(
            "esperados 66 livros, o arquivo tem {}",
            books.len()
        )));
    }
    Ok(books)
}

/// Mais que isso, a leitura fica picada demais.
pub const MAX_PARTS: usize = 3;

/// Divide um versículo que passa de `max` letras em até [`MAX_PARTS`] partes de tamanho parecido,
/// de preferência depois de uma pontuação. Igual ao `splitVerse` de `bible.ts`.
pub fn split_verse(text: &str, max: usize) -> Vec<String> {
    let chars: Vec<char> = text.trim().chars().collect();
    let parts = chars.len().div_ceil(max.max(1)).clamp(1, MAX_PARTS);
    let piece = chars.len() as f32 / parts as f32;
    let mut out = Vec::new();
    let mut from = 0;
    for k in 1..parts {
        let target = piece * k as f32;
        let cost = |i: usize| {
            let bonus = match chars[i - 1] {
                '.' | ';' | ':' | '!' | '?' => 0.3,
                ',' => 0.2,
                _ => 0.0,
            };
            (i as f32 - target).abs() - bonus * piece
        };
        let cut = (from + 1..chars.len()).filter(|&i| chars[i].is_whitespace()).min_by(|&a, &b| cost(a).total_cmp(&cost(b)));
        let Some(cut) = cut else { break };
        out.push(chars[from..cut].iter().collect::<String>().trim().to_string());
        from = cut + 1;
    }
    out.push(chars[from..].iter().collect::<String>().trim().to_string());
    out.retain(|p| !p.is_empty());
    if out.is_empty() { vec![String::new()] } else { out }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_verses_split_in_up_to_three_parts() {
        assert_eq!(split_verse("Jesus chorou.", 60), ["Jesus chorou."]);
        assert_eq!(split_verse("Jesus chorou.", usize::MAX).len(), 1);
        let v = "Porque Deus amou o mundo de tal maneira que deu o seu Filho unigênito, para que todo aquele que nele crê não pereça, mas tenha a vida eterna.";
        let two = split_verse(v, 80);
        assert_eq!(two.len(), 2);
        assert!(two[0].ends_with("unigênito,"), "corta na pontuação: {two:?}");
        assert_eq!(two.join(" "), v, "nada se perde");
        let many = split_verse(v, 10);
        assert_eq!(many.len(), MAX_PARTS, "nunca passa de três");
        assert_eq!(many.join(" "), v);
    }
}
