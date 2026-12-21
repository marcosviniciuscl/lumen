//! Importar apresentação (prancha 09): PowerPoint/ODP viram PDF pelo
//! LibreOffice (sem janela) e o PDF vira imagens (pdftoppm) ou texto
//! (pdftotext), uma por slide.

use crate::{err, media::media_dir, AppState, CmdResult};
use lumen_core::model::Slide;
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::process::Command;
use tauri::{AppHandle, Manager};

#[derive(Serialize)]
pub struct Presentation {
    title: String,
    slides: Vec<Slide>,
    /// Quanto tempo levou (ms).
    ms: u64,
    size: u64,
    /// Programas usados, para mostrar ("LibreOffice + pdftoppm").
    tools: String,
}

fn run(cmd: &mut Command, what: &str) -> CmdResult<()> {
    let out = cmd.output().map_err(|e| {
        if e.kind() == std::io::ErrorKind::NotFound {
            format!("{what} não está instalado neste computador")
        } else {
            e.to_string()
        }
    })?;
    if !out.status.success() {
        return Err(format!("{what} falhou: {}", String::from_utf8_lossy(&out.stderr).trim()));
    }
    Ok(())
}

/// PowerPoint/ODP/Keynote → PDF (LibreOffice). PDF passa direto.
fn to_pdf(src: &Path, tmp: &Path) -> CmdResult<(PathBuf, bool)> {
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
                return Err("o LibreOffice não conseguiu abrir este arquivo".into());
            }
            Ok((pdf, true))
        }
        _ => Err("formato não suportado: use PowerPoint (.pptx/.ppt), ODP, Keynote exportado ou PDF".into()),
    }
}

/// Texto de cada página (separadas por quebra de página).
fn page_texts(pdf: &Path) -> CmdResult<Vec<String>> {
    let out = Command::new("pdftotext").args(["-enc", "UTF-8"]).arg(pdf).arg("-").output().map_err(|e| {
        if e.kind() == std::io::ErrorKind::NotFound {
            "pdftotext (poppler-utils) não está instalado neste computador".to_string()
        } else {
            e.to_string()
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

#[tauri::command]
pub async fn import_presentation(app: AppHandle, path: String, mode: String) -> CmdResult<Presentation> {
    let media = media_dir(&app)?;
    let started = std::time::Instant::now();
    tauri::async_runtime::spawn_blocking(move || {
        let src = PathBuf::from(&path);
        let size = std::fs::metadata(&src).map_err(err)?.len();
        if size > 500 * 1024 * 1024 {
            return Err("arquivo maior que 500 MB".into());
        }
        let title = src.file_stem().and_then(|s| s.to_str()).unwrap_or("Apresentação").to_string();
        let tmp = tempfile::tempdir().map_err(err)?;
        let (pdf, converted) = to_pdf(&src, tmp.path())?;
        let texts = page_texts(&pdf).unwrap_or_default();
        let mut tools = if converted { vec!["LibreOffice"] } else { vec![] };

        let slides = if mode == "text" {
            tools.push("pdftotext");
            if texts.is_empty() {
                return Err("não achei texto neste arquivo (talvez sejam só imagens): use “Fiel ao original”".into());
            }
            texts
                .iter()
                .enumerate()
                .map(|(i, t)| Slide { label: label_of(t, i + 1), text: t.clone(), footer: None, image: None })
                .collect()
        } else {
            tools.push("pdftoppm");
            let folder = format!("apresentacoes/{}", uuid::Uuid::new_v4());
            let out = media.join(&folder);
            std::fs::create_dir_all(&out).map_err(err)?;
            run(
                Command::new("pdftoppm")
                    .args(["-png", "-scale-to-x", "1920", "-scale-to-y", "-1"])
                    .arg(&pdf)
                    .arg(out.join("s")),
                "pdftoppm (poppler-utils)",
            )?;
            let mut files: Vec<String> = std::fs::read_dir(&out)
                .map_err(err)?
                .filter_map(|e| e.ok()?.file_name().into_string().ok())
                .filter(|n| n.ends_with(".png"))
                .collect();
            // s-01.png, s-02.png… (o número tem zeros à esquerda conforme o total).
            files.sort();
            if files.is_empty() {
                return Err("o arquivo não tem páginas".into());
            }
            files
                .iter()
                .enumerate()
                .map(|(i, f)| {
                    let t = texts.get(i).cloned().unwrap_or_default();
                    Slide { label: label_of(&t, i + 1), text: String::new(), footer: None, image: Some(format!("{folder}/{f}")) }
                })
                .collect()
        };
        Ok(Presentation { title, slides, ms: started.elapsed().as_millis() as u64, size, tools: tools.join(" + ") })
    })
    .await
    .map_err(err)?
}

/// Endereço da página de votação do quiz e o QR para o telão.
#[derive(Serialize)]
pub struct QuizLink {
    url: Option<String>,
    qr: Option<String>,
}

#[tauri::command]
pub fn quiz_link(app: AppHandle) -> QuizLink {
    let st = app.state::<AppState>();
    let port = st.server.lock().ok().as_deref().and_then(|s| s.as_ref()).filter(|h| !h.addr.ip().is_loopback()).map(|h| h.addr.port());
    let url = port.and_then(|p| crate::local_ip().map(|ip| format!("http://{ip}:{p}/quiz")));
    let qr = url.as_deref().and_then(crate::screens::qr_svg);
    QuizLink { url, qr }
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
    #[ignore = "precisa do pdftoppm e do LibreOffice"]
    fn converts_a_real_pdf() {
        // Gera um PDF de 2 páginas com o LibreOffice a partir de um texto.
        let dir = tempfile::tempdir().unwrap();
        let txt = dir.path().join("a.txt");
        std::fs::write(&txt, "Primeira\u{c}Segunda").unwrap();
        run(Command::new("soffice").args(["--headless", "--convert-to", "pdf", "--outdir"]).arg(dir.path()).arg(&txt).env("HOME", dir.path()), "LibreOffice").unwrap();
        let pages = page_texts(&dir.path().join("a.pdf")).unwrap();
        assert!(pages.iter().any(|p| p.contains("Primeira")));
    }
}
