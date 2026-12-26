//! Modo de depuração (Configurações › Geral › Relatar um problema): o que a
//! tela anota no registro e o relatório de erro, um arquivo de texto com o
//! sistema, as telas, as configurações, o estado e o fim do `lumen.log`.

use std::{fs, path::Path};

use lumen_core::{
    engine::{clip, summarize},
    GeneralSettings, PerfSettings,
};
use serde::Serialize;
use serde_json::Value;
use tauri::{AppHandle, Manager};

use crate::{config, err, AppState, CmdResult};

/// Uma anotação vinda da interface (erros do JavaScript, ações, navegação).
#[tauri::command]
pub fn ui_log(level: String, message: String) {
    let m = clip(&message, 2000);
    match level.as_str() {
        "error" => tracing::error!(target: "lumen::tela", "{m}"),
        "warn" => tracing::warn!(target: "lumen::tela", "{m}"),
        "info" => tracing::info!(target: "lumen::tela", "{m}"),
        "trace" => tracing::trace!(target: "lumen::tela", "{m}"),
        _ => tracing::debug!(target: "lumen::tela", "{m}"),
    }
}

#[derive(Serialize)]
pub struct Report {
    pub path: String,
    pub text: String,
}

/// Linhas do fim do registro que vão no relatório.
const LOG_LINES: usize = 2000;

/// Monta o relatório, grava em `<pasta de registro>/relatorios/` e devolve o texto.
#[tauri::command]
pub async fn bug_report(app: AppHandle, note: String) -> CmdResult<Report> {
    let note = clip(note.trim(), 4000);
    if !note.is_empty() {
        tracing::info!(target: "lumen::relatorio", "o operador descreveu o problema: {note}");
    }
    let text = tauri::async_runtime::spawn_blocking({
        let app = app.clone();
        move || build(&app, &note)
    })
    .await
    .map_err(err)?;
    let dir = config::log_dir(&app).ok_or("pasta de registro indisponível")?.join("relatorios");
    fs::create_dir_all(&dir).map_err(err)?;
    let path = dir.join(format!("lumen-relatorio-{}.txt", chrono::Local::now().format("%Y-%m-%d_%H-%M-%S")));
    fs::write(&path, &text).map_err(err)?;
    tracing::info!(target: "lumen::relatorio", "relatório de erro gravado em {}", path.display());
    Ok(Report { path: path.display().to_string(), text })
}

#[tauri::command]
pub fn open_reports_folder(app: AppHandle) -> CmdResult<()> {
    let dir = config::log_dir(&app).ok_or("pasta de registro indisponível")?.join("relatorios");
    fs::create_dir_all(&dir).map_err(err)?;
    config::reveal(&dir)
}

fn build(app: &AppHandle, note: &str) -> String {
    let st = app.state::<AppState>();
    let db = st.engine.db();
    let general = GeneralSettings::load(&db).unwrap_or_default();
    let perf = PerfSettings::load(&db).unwrap_or_default();
    drop(db);
    let mut r = String::new();
    let mut line = |s: String| {
        r.push_str(&s);
        r.push('\n');
    };

    line("# Relatório de erro do Lumen".into());
    line(format!("Gerado em: {} (horário deste computador)", chrono::Local::now().format("%d/%m/%Y %H:%M:%S")));
    line(format!("O que aconteceu: {}", if note.is_empty() { "(não descrito)" } else { note }));
    line(format!(
        "Modo de depuração: {}",
        if config::debug_on() {
            "ligado"
        } else {
            "DESLIGADO (o registro tem pouco detalhe; ligue o modo de depuração, repita o problema e gere outro)"
        }
    ));

    line("\n## Programa e sistema".into());
    line(format!("Lumen {}", app.package_info().version));
    line(format!(
        "Sistema: {} · {} · núcleo {}",
        sysinfo::System::long_os_version().unwrap_or_else(|| std::env::consts::OS.into()),
        std::env::consts::ARCH,
        sysinfo::System::kernel_version().unwrap_or_default()
    ));
    if cfg!(target_os = "linux") {
        let env = |k: &str| std::env::var(k).unwrap_or_else(|_| "?".into());
        line(format!(
            "Área de trabalho: {} · sessão {} · pacote: {}",
            env("XDG_CURRENT_DESKTOP"),
            env("XDG_SESSION_TYPE"),
            if std::env::var_os("APPIMAGE").is_some() {
                "AppImage solto"
            } else if std::env::var_os("APPDIR").is_some() {
                "instalado (AppImage extraído)"
            } else {
                "sem AppImage"
            }
        ));
    }
    line(format!("WebView: {}", tauri::webview_version().unwrap_or_else(|e| format!("? ({e})"))));
    let hw = crate::hardware::detect(None);
    line(format!(
        "Processador: {} ({} núcleos) · memória: {:.1} GB",
        hw.cpu,
        hw.threads,
        hw.ram_mb as f64 / 1024.0
    ));
    line(format!(
        "Placa de vídeo: {} ({:?}){}",
        hw.gpu_name,
        hw.gpu,
        if hw.driver_problem { " · DRIVER COM PROBLEMA" } else { "" }
    ));
    line(format!("libmpv (vídeo no telão nativo): {}", if lumen_render::mpv::api().is_some() { "encontrada" } else { "não encontrada" }));
    line(format!("ffmpeg (câmeras e transmissão): {}", ffmpeg_version()));
    line(format!(
        "Bandeja: {} · abrir ao ligar: {}",
        if crate::tray::visible(app) { "aparece" } else { "sem lugar para o ícone" },
        if crate::autostart::enabled() { "sim" } else { "não" }
    ));
    if let Ok(dir) = app.path().app_data_dir() {
        line(format!("Pasta de dados: {}", dir.display()));
    }

    line("\n## Monitores".into());
    let primary = app.primary_monitor().ok().flatten().and_then(|m| m.name().cloned());
    match app.available_monitors() {
        Ok(list) => {
            for (i, m) in list.iter().enumerate() {
                let name = m.name().cloned().unwrap_or_else(|| "?".into());
                line(format!(
                    "{}. {} · {}×{} em ({}, {}) · escala {}{}",
                    i + 1,
                    name,
                    m.size().width,
                    m.size().height,
                    m.position().x,
                    m.position().y,
                    m.scale_factor(),
                    if primary.as_deref() == Some(name.as_str()) { " · principal" } else { "" }
                ));
            }
        }
        Err(e) => line(format!("não consegui listar: {e}")),
    }
    let windows: Vec<String> = app.webview_windows().keys().cloned().collect();
    line(format!("Janelas abertas: {}", windows.join(", ")));

    line("\n## Telões (saídas)".into());
    line(json(&crate::screens::outputs(&st)));

    line("\n## Estado agora".into());
    let s = st.engine.snapshot();
    line(summarize(&s));
    let cams: Vec<&str> = s.cameras.iter().map(|c| c.name.as_str()).collect();
    line(format!(
        "Câmeras: {} · cenas por saída: {} · interativo: {}",
        if cams.is_empty() { "nenhuma".into() } else { cams.join(", ") },
        s.buses.len(),
        clip(&serde_json::to_string(&s.interactive).unwrap_or_default(), 200)
    ));

    line("\n## Configurações gerais".into());
    line(json(&general));
    line("\n## Desempenho".into());
    line(json(&perf));

    line(format!("\n## Registro (últimas {LOG_LINES} linhas de lumen.log)"));
    match config::log_dir(app) {
        Some(dir) => line(log_tail(&dir, LOG_LINES)),
        None => line("(pasta de registro indisponível)".into()),
    }
    r
}

/// O que mudou entre duas versões de uma configuração (`texto.font: "Inter" → "Lato"`),
/// para o registro. Desce nos objetos; listas contam como um valor só.
pub fn changes<T: Serialize>(before: &T, after: &T) -> String {
    fn walk(path: &str, a: &Value, b: &Value, out: &mut Vec<String>) {
        match (a, b) {
            (Value::Object(x), Value::Object(y)) => {
                for (k, vb) in y {
                    let p = if path.is_empty() { k.clone() } else { format!("{path}.{k}") };
                    walk(&p, x.get(k).unwrap_or(&Value::Null), vb, out);
                }
            }
            _ if a != b => out.push(format!("{path}: {} → {}", clip(&a.to_string(), 80), clip(&b.to_string(), 80))),
            _ => {}
        }
    }
    let (mut a, mut b) = (serde_json::to_value(before).unwrap_or_default(), serde_json::to_value(after).unwrap_or_default());
    redact(&mut a);
    redact(&mut b);
    let mut out = vec![];
    walk("", &a, &b, &mut out);
    if out.is_empty() { "nada".into() } else { out.join(" · ") }
}

/// JSON legível, sem senhas, PIN e chaves.
fn json<T: Serialize>(v: &T) -> String {
    let mut v = serde_json::to_value(v).unwrap_or(Value::Null);
    redact(&mut v);
    serde_json::to_string_pretty(&v).unwrap_or_default()
}

fn redact(v: &mut Value) {
    match v {
        Value::Object(map) => {
            for (k, x) in map.iter_mut() {
                let k = k.to_lowercase();
                let secret = k == "pin"
                    || k.ends_with("_key") && k != "play_key"
                    || ["password", "senha", "token", "secret"].iter().any(|s| k.contains(s));
                if secret && x.as_str().is_some_and(|s| !s.is_empty()) {
                    *x = Value::String("(escondido)".into());
                } else {
                    redact(x);
                }
            }
        }
        Value::Array(a) => a.iter_mut().for_each(redact),
        _ => {}
    }
}

/// As últimas `n` linhas do registro (junta o `lumen.old.log` se o atual é curto).
fn log_tail(dir: &Path, n: usize) -> String {
    let read = |name: &str| fs::read(dir.join(name)).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
    let now = read("lumen.log");
    let mut lines: Vec<&str> = now.lines().collect();
    let old;
    if lines.len() < n {
        old = read("lumen.old.log");
        let mut before: Vec<&str> = old.lines().collect();
        before.append(&mut lines);
        lines = before;
    }
    let start = lines.len().saturating_sub(n);
    if lines.is_empty() {
        return "(registro vazio)".into();
    }
    lines[start..].join("\n")
}

fn ffmpeg_version() -> String {
    let prog = lumen_core::tools::program("ffmpeg");
    let mut cmd = std::process::Command::new(&prog);
    cmd.arg("-version");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // sem janela de console
    }
    match cmd.output() {
        Ok(o) => {
            let out = String::from_utf8_lossy(&o.stdout);
            let first = out.lines().next().unwrap_or("?");
            first.split(" Copyright").next().unwrap_or(first).to_string()
        }
        Err(_) => format!("não encontrado ({})", prog.to_string_lossy()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redact_hides_secrets_but_keeps_shortcuts_and_song_keys() {
        let mut v = serde_json::json!({
            "pin": "1234",
            "stream_key": "abc",
            "obs_password": "x",
            "play_key": "G",
            "controls": { "keys": { "next": "ArrowRight" } },
            "list": [{ "token": "t" }, { "token": "" }]
        });
        redact(&mut v);
        assert_eq!(v["pin"], "(escondido)");
        assert_eq!(v["stream_key"], "(escondido)");
        assert_eq!(v["obs_password"], "(escondido)");
        assert_eq!(v["play_key"], "G");
        assert_eq!(v["controls"]["keys"]["next"], "ArrowRight");
        assert_eq!(v["list"][0]["token"], "(escondido)");
        assert_eq!(v["list"][1]["token"], "");
    }

    #[test]
    fn changes_lists_only_what_changed() {
        let a = serde_json::json!({ "text": { "font": "Inter", "size": 1 }, "pin": "1", "x": [1] });
        let b = serde_json::json!({ "text": { "font": "Lato", "size": 1 }, "pin": "2", "x": [1, 2] });
        assert_eq!(changes(&a, &b), "text.font: \"Inter\" → \"Lato\" · x: [1] → [1,2]");
        assert_eq!(changes(&a, &a), "nada");
    }

    #[test]
    fn log_tail_joins_the_old_file_when_the_new_is_short() {
        let dir = std::env::temp_dir().join(format!("lumen-tail-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("lumen.old.log"), "a\nb\nc\n").unwrap();
        fs::write(dir.join("lumen.log"), "d\ne\n").unwrap();
        assert_eq!(log_tail(&dir, 3), "c\nd\ne");
        assert_eq!(log_tail(&dir, 10), "a\nb\nc\nd\ne");
        fs::remove_dir_all(&dir).unwrap();
    }
}
