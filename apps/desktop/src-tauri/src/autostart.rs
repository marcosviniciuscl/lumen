//! Abrir o Lumen ao ligar o computador (Configurações › Geral e menu da bandeja).
//!
//! - Linux: `~/.config/autostart/lumen.desktop` (padrão XDG, vale para GNOME,
//!   KDE, XFCE, Cinnamon…). No AppImage usa o caminho do arquivo `.AppImage`;
//!   no instalado (o AppImage extraído), o `AppRun` da pasta dele.
//! - Windows: valor `Lumen` na chave `Run` do usuário (pelo `reg.exe`).
//!
//! O estado vem sempre do sistema (não fica no banco): se a pessoa apagar a
//! entrada por fora, a opção aparece desligada.

/// Caminho do programa para o sistema abrir.
fn exe() -> Result<String, String> {
    // AppImage: o executável roda de uma pasta temporária; o que vale é o arquivo.
    if let Ok(p) = std::env::var("APPIMAGE") {
        if !p.is_empty() {
            return Ok(p);
        }
    }
    // Instalado (extraído): pelo `AppRun`, que prepara o ambiente (plugins do
    // GStreamer, GTK) antes de abrir o Lumen.
    if let Some(app) = std::env::var_os("APPDIR").map(|d| std::path::PathBuf::from(d).join("AppRun")).filter(|p| p.is_file()) {
        return Ok(app.to_string_lossy().into_owned());
    }
    std::env::current_exe().map(|p| p.to_string_lossy().into_owned()).map_err(|e| format!("Não achei o programa: {e}"))
}

#[cfg(target_os = "linux")]
mod sys {
    use std::path::PathBuf;

    pub fn file() -> Option<PathBuf> {
        let base = std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
        Some(base.join("autostart").join("lumen.desktop"))
    }

    /// Conteúdo do atalho de início. `Exec` entre aspas (caminho com espaço).
    pub fn entry(exe: &str) -> String {
        let quoted = exe.replace('\\', "\\\\").replace('"', "\\\"").replace('`', "\\`").replace('$', "\\$");
        format!(
            "[Desktop Entry]\nType=Application\nName=Lumen\nComment=Apresentação para igrejas\nExec=\"{quoted}\"\n\
             Terminal=false\nX-GNOME-Autostart-enabled=true\n"
        )
    }

    pub fn enabled() -> bool {
        let Some(f) = file() else { return false };
        match std::fs::read_to_string(f) {
            Ok(s) => !s.contains("Hidden=true") && !s.contains("X-GNOME-Autostart-enabled=false"),
            Err(_) => false,
        }
    }

    pub fn set(on: bool) -> Result<(), String> {
        let f = file().ok_or("Pasta do usuário não encontrada")?;
        if on {
            std::fs::create_dir_all(f.parent().unwrap()).map_err(|e| e.to_string())?;
            std::fs::write(&f, entry(&super::exe()?)).map_err(|e| format!("Não consegui criar {}: {e}", f.display()))
        } else {
            match std::fs::remove_file(&f) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.to_string()),
                _ => Ok(()),
            }
        }
    }
}

#[cfg(windows)]
mod sys {
    use std::os::windows::process::CommandExt;
    use std::process::Command;

    const KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
    /// Sem piscar uma janela preta do prompt.
    const NO_WINDOW: u32 = 0x0800_0000;

    fn reg(args: &[&str]) -> std::io::Result<std::process::Output> {
        Command::new("reg").args(args).creation_flags(NO_WINDOW).output()
    }

    pub fn enabled() -> bool {
        reg(&["query", KEY, "/v", "Lumen"]).is_ok_and(|o| o.status.success())
    }

    pub fn set(on: bool) -> Result<(), String> {
        let out = if on {
            let value = format!("\"{}\"", super::exe()?);
            reg(&["add", KEY, "/v", "Lumen", "/t", "REG_SZ", "/d", &value, "/f"])
        } else {
            if !enabled() {
                return Ok(());
            }
            reg(&["delete", KEY, "/v", "Lumen", "/f"])
        }
        .map_err(|e| e.to_string())?;
        if out.status.success() {
            Ok(())
        } else {
            Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
        }
    }
}

#[cfg(not(any(target_os = "linux", windows)))]
mod sys {
    pub fn enabled() -> bool {
        false
    }
    pub fn set(_on: bool) -> Result<(), String> {
        Err("Disponível só no Linux e no Windows.".into())
    }
}

pub fn enabled() -> bool {
    sys::enabled()
}

pub fn set(on: bool) -> Result<(), String> {
    sys::set(on)
}

/// O programa mudou de lugar (o AppImage foi instalado): se abre ao ligar o
/// computador, passa a abrir o novo.
pub fn repoint(path: &str) {
    #[cfg(target_os = "linux")]
    if enabled() && !path.is_empty() {
        if let Some(f) = sys::file() {
            let _ = std::fs::write(f, sys::entry(path));
        }
    }
    #[cfg(not(target_os = "linux"))]
    let _ = path;
}

#[tauri::command]
pub fn autostart_enabled() -> bool {
    enabled()
}

/// Liga ou desliga e devolve como ficou. Atualiza o menu da bandeja.
#[tauri::command]
pub fn set_autostart(app: tauri::AppHandle, on: bool) -> Result<bool, String> {
    tracing::debug!(target: "lumen::config", "abrir ao ligar o computador: {on}");
    set(on).inspect_err(|e| tracing::warn!("abrir ao ligar: {e}"))?;
    let now = enabled();
    crate::tray::sync_autostart(&app, now);
    Ok(now)
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    #[test]
    fn desktop_entry_quotes_the_path() {
        let e = super::sys::entry("/home/ana/Meus Programas/Lumen.AppImage");
        assert!(e.contains("Exec=\"/home/ana/Meus Programas/Lumen.AppImage\"\n"), "{e}");
        assert!(e.starts_with("[Desktop Entry]\nType=Application\n"));
        assert!(super::sys::entry("/x/a$b").contains("Exec=\"/x/a\\$b\""));
    }
}
