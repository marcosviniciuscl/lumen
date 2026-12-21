//! Apresentações (PowerPoint, ODP, Keynote exportado, PDF). Ficam na mídia, como os vídeos:
//! importadas uma vez (no computador ou enviadas pelo celular), projetadas quando quiser.
//!
//! Conversão: o LibreOffice (sem janela) passa para PDF e o poppler transforma cada página
//! numa imagem Full HD (`pdftoppm`) ou em texto (`pdftotext`). As imagens ficam em
//! `<pasta de mídia>/apresentacoes/<uuid>/`; o banco guarda os slides com o caminho relativo.

use std::path::{Path, PathBuf};
use std::process::Command;

use rusqlite::{params, OptionalExtension, Row};
use serde::{Deserialize, Serialize};

use crate::db::Db;
use crate::model::Slide;
use crate::{Error, Result};

/// Extensões aceitas.
pub const EXTS: &[&str] = &["pptx", "ppt", "pps", "ppsx", "odp", "key", "pdf"];

/// Pasta (dentro da mídia) onde ficam as imagens das apresentações.
pub const FOLDER: &str = "apresentacoes";

/// Tamanho máximo do arquivo.
pub const MAX_BYTES: u64 = 500 * 1024 * 1024;

pub fn is_presentation(name: &str) -> bool {
    name.rsplit_once('.').is_some_and(|(_, e)| EXTS.contains(&e.to_lowercase().as_str()))
}

pub(crate) const SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS presentations (
    id         INTEGER PRIMARY KEY,
    title      TEXT NOT NULL,
    slides     TEXT NOT NULL,
    size_bytes INTEGER NOT NULL DEFAULT 0,
    from_phone INTEGER NOT NULL DEFAULT 0,
    added_at   INTEGER NOT NULL DEFAULT (unixepoch())
);
"#;

/// Apresentação guardada na mídia.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Presentation {
    pub id: i64,
    pub title: String,
    pub slides: Vec<Slide>,
    pub size_bytes: u64,
    /// Veio de um celular.
    pub from_phone: bool,
    /// Segundos desde 1970.
    pub added_at: i64,
}

/// Resultado da conversão, antes de guardar (a pessoa pode deixar slides de fora).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Converted {
    pub title: String,
    pub slides: Vec<Slide>,
    /// Quanto tempo levou (ms).
    pub ms: u64,
    pub size: u64,
    /// Programas usados, para mostrar ("LibreOffice + pdftoppm").
    pub tools: String,
}

fn run(cmd: &mut Command, what: &str) -> Result<()> {
    let out = cmd.output().map_err(|e| {
        if e.kind() == std::io::ErrorKind::NotFound {
            Error::Invalid(format!("{what} não está instalado neste computador"))
        } else {
            Error::Io(e)
        }
    })?;
    if !out.status.success() {
        return Err(Error::Invalid(format!("{what} falhou: {}", String::from_utf8_lossy(&out.stderr).trim())));
    }
    Ok(())
}

/// PowerPoint/ODP/Keynote → PDF (LibreOffice). PDF passa direto.
fn to_pdf(src: &Path, tmp: &Path) -> Result<(PathBuf, bool)> {
    let ext = src.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
    match ext.as_str() {
        "pdf" => Ok((src.to_path_buf(), false)),
        "pptx" | "ppt" | "odp" | "key" | "pps" | "ppsx" => {
            let soffice = if cfg!(windows) { "soffice.exe" } else { "soffice" };
            run(
                Command::new(soffice)
                    .args(["--headless", "--norestore", "--convert-to", "pdf", "--outdir"])
                    .arg(tmp)
                    .arg(src)
                    // Perfil próprio: não briga com um LibreOffice aberto.
                    .env("HOME", tmp),
                "LibreOffice",
            )?;
            let stem = src.file_stem().unwrap_or_default();
            let pdf = tmp.join(stem).with_extension("pdf");
            if !pdf.exists() {
                return Err(Error::Invalid("o LibreOffice não conseguiu abrir este arquivo".into()));
            }
            Ok((pdf, true))
        }
        _ => Err(Error::Invalid("formato não suportado: use PowerPoint (.pptx/.ppt), ODP, Keynote exportado ou PDF".into())),
    }
}

/// Texto de cada página (separadas por quebra de página).
fn page_texts(pdf: &Path) -> Result<Vec<String>> {
    let out = Command::new("pdftotext").args(["-enc", "UTF-8"]).arg(pdf).arg("-").output().map_err(|e| {
        if e.kind() == std::io::ErrorKind::NotFound {
            Error::Invalid("pdftotext (poppler-utils) não está instalado neste computador".into())
        } else {
            Error::Io(e)
        }
    })?;
    let text = String::from_utf8_lossy(&out.stdout);
    let mut pages: Vec<String> = text.split('\u{c}').map(clean).collect();
    // O pdftotext termina com uma quebra de página a mais.
    if pages.last().is_some_and(|p| p.is_empty()) {
        pages.pop();
    }
    Ok(pages)
}

/// Junta linhas soltas e tira espaços sobrando.
fn clean(page: &str) -> String {
    let lines: Vec<&str> = page.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    lines.join("\n")
}

fn label_of(text: &str, n: usize) -> String {
    let first: String = text.lines().next().unwrap_or("").chars().take(28).collect();
    if first.is_empty() {
        format!("Slide {n}")
    } else {
        first
    }
}

/// "Pregação domingo.pptx" → "Pregação domingo".
pub fn title_of(name: &str) -> String {
    let base = name.rsplit(['/', '\\']).next().unwrap_or(name);
    let stem = base.rsplit_once('.').map(|(s, _)| s).unwrap_or(base).trim();
    if stem.is_empty() {
        "Apresentação".into()
    } else {
        stem.into()
    }
}

/// Converte o arquivo em slides. `src` precisa ter a extensão certa (o LibreOffice decide o
/// formato por ela); `name` é o nome original, que vira o título. `text`: extrai o texto (slides
/// do Lumen, com o tema da igreja) em vez de imagens fiéis ao original. Demora alguns segundos:
/// chame fora da thread da tela.
pub fn convert(src: &Path, name: &str, media_dir: &Path, text: bool) -> Result<Converted> {
    let started = std::time::Instant::now();
    let size = std::fs::metadata(src)?.len();
    if size > MAX_BYTES {
        return Err(Error::Invalid("arquivo maior que 500 MB".into()));
    }
    let tmp = tempfile::tempdir()?;
    let (pdf, converted) = to_pdf(src, tmp.path())?;
    let texts = page_texts(&pdf).unwrap_or_default();
    let mut tools = if converted { vec!["LibreOffice"] } else { vec![] };

    let slides = if text {
        tools.push("pdftotext");
        if texts.iter().all(|t| t.is_empty()) {
            return Err(Error::Invalid(
                "não achei texto neste arquivo (talvez sejam só imagens): use “Fiel ao original”".into(),
            ));
        }
        texts.iter().enumerate().map(|(i, t)| Slide::new(label_of(t, i + 1), t.clone())).collect()
    } else {
        tools.push("pdftoppm");
        let folder = format!("{FOLDER}/{}", uuid::Uuid::new_v4());
        let out = media_dir.join(&folder);
        std::fs::create_dir_all(&out)?;
        let made = run(
            Command::new("pdftoppm").args(["-png", "-scale-to-x", "1920", "-scale-to-y", "-1"]).arg(&pdf).arg(out.join("s")),
            "pdftoppm (poppler-utils)",
        );
        let mut files: Vec<String> = std::fs::read_dir(&out)?
            .filter_map(|e| e.ok()?.file_name().into_string().ok())
            .filter(|n| n.ends_with(".png"))
            .collect();
        if let Err(e) = made.and_then(|_| if files.is_empty() { Err(Error::Invalid("o arquivo não tem páginas".into())) } else { Ok(()) }) {
            let _ = std::fs::remove_dir_all(&out);
            return Err(e);
        }
        // s-01.png, s-02.png… (o número tem zeros à esquerda conforme o total).
        files.sort();
        files
            .iter()
            .enumerate()
            .map(|(i, f)| {
                let t = texts.get(i).cloned().unwrap_or_default();
                Slide { image: Some(format!("{folder}/{f}")), ..Slide::new(label_of(&t, i + 1), "") }
            })
            .collect()
    };
    Ok(Converted { title: title_of(name), slides, ms: started.elapsed().as_millis() as u64, size, tools: tools.join(" + ") })
}

/// Imagens de apresentação usadas por estes slides (só caminhos dentro de `apresentacoes/`).
fn images(slides: &[Slide]) -> impl Iterator<Item = &str> {
    slides
        .iter()
        .filter_map(|s| s.image.as_deref())
        .filter(|p| p.starts_with(&format!("{FOLDER}/")) && !p.contains(".."))
}

/// Apaga as imagens da conversão que não ficaram em `kept` (slides deixados de fora, ou tudo
/// quando a importação foi cancelada) e as pastas que ficaram vazias.
pub fn remove_images(media_dir: &Path, all: &[Slide], kept: &[Slide]) {
    let keep: std::collections::HashSet<&str> = images(kept).collect();
    let mut dirs = std::collections::BTreeSet::new();
    for img in images(all).filter(|p| !keep.contains(p)) {
        let path = media_dir.join(img);
        let _ = std::fs::remove_file(&path);
        if let Some(d) = path.parent() {
            dirs.insert(d.to_path_buf());
        }
    }
    for d in dirs {
        // Só apaga se estiver vazia.
        let _ = std::fs::remove_dir(d);
    }
}

const COLS: &str = "id, title, slides, size_bytes, from_phone, added_at";

fn row(r: &Row) -> rusqlite::Result<Presentation> {
    let slides: String = r.get(2)?;
    Ok(Presentation {
        id: r.get(0)?,
        title: r.get(1)?,
        slides: serde_json::from_str(&slides).unwrap_or_default(),
        size_bytes: r.get::<_, i64>(3)? as u64,
        from_phone: r.get(4)?,
        added_at: r.get(5)?,
    })
}

impl Db {
    pub fn add_presentation(&self, title: &str, slides: &[Slide], size_bytes: u64, from_phone: bool) -> Result<Presentation> {
        if slides.is_empty() {
            return Err(Error::Invalid("a apresentação ficou sem slides".into()));
        }
        let title = match title.trim() {
            "" => "Apresentação",
            t => t,
        };
        self.conn().execute(
            "INSERT INTO presentations(title, slides, size_bytes, from_phone) VALUES (?1, ?2, ?3, ?4)",
            params![title, serde_json::to_string(slides)?, size_bytes as i64, from_phone],
        )?;
        self.get_presentation(self.conn().last_insert_rowid())
    }

    pub fn get_presentation(&self, id: i64) -> Result<Presentation> {
        self.conn()
            .query_row(&format!("SELECT {COLS} FROM presentations WHERE id = ?1"), [id], row)
            .optional()?
            .ok_or_else(|| Error::NotFound(format!("apresentação {id}")))
    }

    /// Mais novas primeiro; `query` procura no título.
    pub fn list_presentations(&self, query: &str) -> Result<Vec<Presentation>> {
        let like = format!("%{}%", query.trim().to_lowercase());
        let mut st = self
            .conn()
            .prepare(&format!("SELECT {COLS} FROM presentations WHERE lower(title) LIKE ?1 ORDER BY added_at DESC, id DESC"))?;
        let v = st.query_map([like], row)?.collect::<std::result::Result<Vec<_>, _>>()?;
        Ok(v)
    }

    pub fn rename_presentation(&self, id: i64, title: &str) -> Result<()> {
        let title = title.trim();
        if title.is_empty() {
            return Err(Error::Invalid("o nome não pode ficar vazio".into()));
        }
        self.conn().execute("UPDATE presentations SET title = ?2 WHERE id = ?1", params![id, title])?;
        Ok(())
    }

    /// Tira do banco e devolve a apresentação (quem chama apaga as imagens com [`remove_images`]).
    pub fn delete_presentation(&self, id: i64) -> Result<Presentation> {
        let p = self.get_presentation(id)?;
        self.conn().execute("DELETE FROM presentations WHERE id = ?1", [id])?;
        Ok(p)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_and_cleanup() {
        assert_eq!(clean("  O Bom Pastor \n\n  Salmos 23  \n"), "O Bom Pastor\nSalmos 23");
        assert_eq!(label_of("", 3), "Slide 3");
        assert_eq!(label_of("Quem é o pastor?\nx", 1), "Quem é o pastor?");
    }

    #[test]
    #[ignore = "precisa do LibreOffice e do poppler (pdftoppm, pdftotext)"]
    fn converts_a_real_file() {
        // Um texto de 2 páginas vira PDF pelo LibreOffice; depois imagens e texto.
        let dir = tempfile::tempdir().unwrap();
        let txt = dir.path().join("a.txt");
        std::fs::write(&txt, "Primeira\u{c}Segunda").unwrap();
        run(
            Command::new("soffice").args(["--headless", "--convert-to", "pdf", "--outdir"]).arg(dir.path()).arg(&txt).env("HOME", dir.path()),
            "LibreOffice",
        )
        .unwrap();
        let pdf = dir.path().join("a.pdf");
        let media = dir.path().join("media");
        let img = convert(&pdf, "Culto.pdf", &media, false).unwrap();
        assert_eq!((img.title.as_str(), img.slides.len()), ("Culto", 2));
        assert!(media.join(img.slides[0].image.as_deref().unwrap()).exists());
        let text = convert(&pdf, "Culto.pdf", &media, true).unwrap();
        assert!(text.slides[0].text.contains("Primeira"));
    }

    #[test]
    fn library_keeps_slides_and_cleans_images() {
        let db = Db::open_in_memory().unwrap();
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join(FOLDER).join("abc");
        std::fs::create_dir_all(&folder).unwrap();
        for f in ["s-1.png", "s-2.png", "s-3.png"] {
            std::fs::write(folder.join(f), b"png").unwrap();
        }
        let all: Vec<Slide> = (1..=3)
            .map(|i| Slide { image: Some(format!("{FOLDER}/abc/s-{i}.png")), ..Slide::new(format!("Slide {i}"), "") })
            .collect();
        // O slide 2 ficou de fora: a imagem dele some, as outras ficam.
        let kept = vec![all[0].clone(), all[2].clone()];
        remove_images(dir.path(), &all, &kept);
        assert!(folder.join("s-1.png").exists() && !folder.join("s-2.png").exists());

        let p = db.add_presentation("  Pregação  ", &kept, 1234, true).unwrap();
        assert_eq!((p.title.as_str(), p.slides.len(), p.from_phone), ("Pregação", 2, true));
        assert_eq!(db.list_presentations("preg").unwrap().len(), 1);
        assert!(db.list_presentations("avisos").unwrap().is_empty());
        db.rename_presentation(p.id, "Avisos").unwrap();
        assert_eq!(db.get_presentation(p.id).unwrap().title, "Avisos");

        // Apagar tira do banco; as imagens e a pasta vazia vão junto.
        let gone = db.delete_presentation(p.id).unwrap();
        remove_images(dir.path(), &gone.slides, &[]);
        assert!(!folder.exists());
        assert!(db.get_presentation(p.id).is_err());
        assert!(db.add_presentation("x", &[], 0, false).is_err());
        assert!(is_presentation("Culto.PPTX") && is_presentation("a.pdf") && !is_presentation("foto.jpg"));
        assert_eq!(title_of("C:\\Users\\a\\Pregação domingo.pptx"), "Pregação domingo");
    }
}
