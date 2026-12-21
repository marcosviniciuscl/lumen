//! Apresentações na mídia (PowerPoint, ODP, PDF). A conversão fica no núcleo
//! (`lumen_core::present`), que o servidor também usa quando o celular manda um arquivo.

use crate::{err, media::media_dir, AppState, CmdResult};
use lumen_core::model::Slide;
use lumen_core::present::{self, Converted, Presentation};
use serde::Serialize;
use std::path::PathBuf;
use tauri::{AppHandle, Emitter, Manager};

fn changed(app: &AppHandle) {
    let _ = app.emit("presentations", ());
}

/// Converte o arquivo; ainda não guarda (a pessoa pode deixar slides de fora).
#[tauri::command]
pub async fn import_presentation(app: AppHandle, path: String, mode: String) -> CmdResult<Converted> {
    let media = media_dir(&app)?;
    tauri::async_runtime::spawn_blocking(move || {
        let src = PathBuf::from(&path);
        present::convert(&src, &path, &media, mode == "text").map_err(err)
    })
    .await
    .map_err(err)?
}

/// Guarda na mídia os slides escolhidos (as imagens dos que ficaram de fora são apagadas).
#[tauri::command]
pub fn save_presentation(app: AppHandle, title: String, all: Vec<Slide>, slides: Vec<Slide>, size: u64) -> CmdResult<Presentation> {
    present::remove_images(&media_dir(&app)?, &all, &slides);
    let p = app.state::<AppState>().engine.db().add_presentation(&title, &slides, size, false).map_err(err)?;
    changed(&app);
    Ok(p)
}

/// Desistiu da importação: apaga as imagens convertidas.
#[tauri::command]
pub fn discard_presentation(app: AppHandle, slides: Vec<Slide>) -> CmdResult<()> {
    present::remove_images(&media_dir(&app)?, &slides, &[]);
    Ok(())
}

#[tauri::command]
pub fn list_presentations(app: AppHandle, query: String) -> CmdResult<Vec<Presentation>> {
    app.state::<AppState>().engine.db().list_presentations(&query).map_err(err)
}

#[tauri::command]
pub fn rename_presentation(app: AppHandle, id: i64, title: String) -> CmdResult<()> {
    app.state::<AppState>().engine.db().rename_presentation(id, &title).map_err(err)?;
    changed(&app);
    Ok(())
}

#[tauri::command]
pub fn delete_presentation(app: AppHandle, id: i64) -> CmdResult<()> {
    let p = app.state::<AppState>().engine.db().delete_presentation(id).map_err(err)?;
    present::remove_images(&media_dir(&app)?, &p.slides, &[]);
    changed(&app);
    Ok(())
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
