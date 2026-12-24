fn main() {
    // O Electron do navegador embutido entra nos pacotes como recurso
    // (tauri.linux.conf.json / tauri.windows.conf.json). Sem ele baixado
    // (scripts/vendor-electron.sh), a pasta vazia deixa compilar do mesmo
    // jeito; o programa avisa que o navegador não veio junto.
    let os = if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") { "windows" } else { "linux" };
    let _ = std::fs::create_dir_all(format!("vendor/{os}/electron"));
    tauri_build::build()
}
