//! Programas de fora que o Lumen usa: ffmpeg (câmeras e transmissão),
//! pdftoppm e pdftotext (PDF) e soffice (PowerPoint, do LibreOffice).
//!
//! O pacote leva os que dá para levar (AppImage: em `usr/bin`, ao lado do
//! executável; Windows: ao lado do .exe, ou na pasta `poppler`), e a cópia de dentro vale mais que a
//! do sistema: o Lumen não depende do que está instalado no computador. O
//! LibreOffice é grande demais para ir junto: esse vem do sistema (no Windows ele não entra no
//! `PATH`: procura na pasta onde se instala). A variável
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
    let mut places: Vec<PathBuf> = dir.map(|d| vec![d.join(&file), d.join("poppler").join(&file)]).unwrap_or_default();
    if cfg!(windows) && name == "soffice" {
        let roots = ["ProgramFiles", "ProgramFiles(x86)"].into_iter().filter_map(std::env::var_os);
        places.extend(roots.map(|r| Path::new(&r).join("LibreOffice").join("program").join(&file)));
    }
    places.into_iter().find(|p| p.is_file()).map(PathBuf::into_os_string).unwrap_or_else(|| file.into())
}

/// `Command` sem a janela preta do console, que no Windows piscaria na frente de tudo.
pub fn command(name: &str) -> std::process::Command {
    #[allow(unused_mut)]
    let mut c = std::process::Command::new(program(name));
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut c, 0x0800_0000);
    c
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
