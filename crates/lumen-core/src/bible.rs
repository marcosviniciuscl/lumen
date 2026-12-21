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
