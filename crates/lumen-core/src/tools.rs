//! Programas de fora que o Lumen usa: ffmpeg (câmeras e transmissão),
//! pdftoppm e pdftotext (PDF) e soffice (PowerPoint, do LibreOffice).
//!
//! O pacote leva os que dá para levar (AppImage: em `usr/bin`, ao lado do
//! executável; Windows: ao lado do .exe), e a cópia de dentro vale mais que a
//! do sistema: o Lumen não depende do que está instalado no computador. O
//! LibreOffice é grande demais para ir junto: esse vem do sistema. A variável
//! `LUMEN_<NOME>` (ex.: `LUMEN_FFMPEG`) troca o programa.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// O programa a chamar (caminho da cópia de dentro, ou o nome, para o sistema
/// procurar no `PATH`).
pub fn program(name: &str) -> OsString {
    let var = format!("LUMEN_{}", name.to_ascii_uppercase());
    if let Some(v) = std::env::var_os(var).filter(|v| !v.is_empty()) {
        return v;
    }
    let dir = std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf));
    find(name, dir.as_deref())
}

fn find(name: &str, dir: Option<&Path>) -> OsString {
    let file = if cfg!(windows) { format!("{name}.exe") } else { name.to_string() };
    dir.map(|d| d.join(&file)).filter(|p| p.is_file()).map(PathBuf::into_os_string).unwrap_or_else(|| file.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_copy_inside_the_package_wins() {
        let dir = tempfile::tempdir().unwrap();
        let file = if cfg!(windows) { "ffmpeg.exe" } else { "ffmpeg" };
        assert_eq!(find("ffmpeg", Some(dir.path())), OsString::from(file), "sem cópia: o do sistema");
        std::fs::write(dir.path().join(file), b"").unwrap();
        assert_eq!(find("ffmpeg", Some(dir.path())), dir.path().join(file).into_os_string());
    }
}
