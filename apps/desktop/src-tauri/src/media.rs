//! Comandos da biblioteca de mídia: copia os arquivos para a pasta de mídia
//! do Lumen e mantém o banco em dia. Os arquivos são servidos às janelas pelo
//! protocolo `asset:` do Tauri (escopo só nessa pasta).

use std::path::{Path, PathBuf};

use lumen_core::media::{self, MediaFilter, MediaInfo, MediaItem, MediaKind};
use tauri::{AppHandle, Emitter, Manager};

use crate::{err, AppState, CmdResult};

pub fn media_dir(app: &AppHandle) -> CmdResult<PathBuf> {
    let dir = app.path().app_data_dir().map_err(err)?.join("media");
    std::fs::create_dir_all(&dir).map_err(err)?;
    Ok(dir)
}

fn changed(app: &AppHandle) {
    let _ = app.emit("media", ());
}

/// Pasta onde ficam os arquivos (a interface monta o endereço `asset:`).
#[tauri::command]
pub fn media_folder(app: AppHandle) -> CmdResult<String> {
    Ok(media_dir(&app)?.to_string_lossy().into_owned())
}

/// Extensões aceitas, para o seletor de arquivos.
#[tauri::command]
pub fn media_extensions() -> (Vec<&'static str>, Vec<&'static str>, Vec<&'static str>) {
    (media::IMAGE_EXTS.to_vec(), media::VIDEO_EXTS.to_vec(), media::AUDIO_EXTS.to_vec())
}

#[tauri::command]
pub fn list_media(app: AppHandle, filter: MediaFilter, query: String) -> CmdResult<Vec<MediaItem>> {
    app.state::<AppState>().engine.db().list_media(filter, &query).map_err(err)
}

#[derive(serde::Serialize)]
pub struct ImportResult {
    added: Vec<MediaItem>,
    /// Arquivos ignorados, com o motivo.
    skipped: Vec<(String, String)>,
}

/// Copia os arquivos para a pasta de mídia e cadastra. A cópia roda fora da
/// thread da interface (vídeo grande demora).
#[tauri::command]
pub async fn import_media(app: AppHandle, paths: Vec<String>, background: bool) -> CmdResult<ImportResult> {
    let dir = media_dir(&app)?;
    let engine = app.state::<AppState>().engine.clone();
    let result = tauri::async_runtime::spawn_blocking(move || {
        let mut out = ImportResult { added: vec![], skipped: vec![] };
        for p in paths {
            let Some(kind) = MediaKind::from_path(&p) else {
                out.skipped.push((p, "formato não suportado".into()));
                continue;
            };
            match copy_in(&dir, Path::new(&p)) {
                Ok((file, size)) => {
                    let name = media::display_name(&p);
                    match engine.db().add_media(kind, &name, &file, size, background) {
                        Ok(m) => out.added.push(m),
                        Err(e) => {
                            let _ = std::fs::remove_file(dir.join(&file));
                            out.skipped.push((p, e.to_string()));
                        }
                    }
                }
                Err(e) => out.skipped.push((p, e)),
            }
        }
        out
    })
    .await
    .map_err(err)?;
    changed(&app);
    Ok(result)
}

/// Copia com nome único, mantendo a extensão (o WebKit usa a extensão para
/// saber o tipo do vídeo).
fn copy_in(dir: &Path, src: &Path) -> Result<(String, u64), String> {
    let ext = src.extension().and_then(|e| e.to_str()).unwrap_or("bin").to_lowercase();
    let file = format!("{}.{ext}", uuid::Uuid::new_v4().simple());
    let size = std::fs::copy(src, dir.join(&file)).map_err(|e| format!("não consegui copiar: {e}"))?;
    Ok((file, size))
}

/// Tamanho/duração descobertos pela interface ao abrir o arquivo.
#[tauri::command]
pub fn set_media_info(app: AppHandle, id: i64, info: MediaInfo) -> CmdResult<()> {
    app.state::<AppState>().engine.db().set_media_info(id, &info).map_err(err)?;
    changed(&app);
    Ok(())
}

/// Grava a miniatura (jpg gerado pela interface a partir de um quadro do vídeo
/// ou da imagem reduzida).
#[tauri::command]
pub fn save_media_thumb(app: AppHandle, id: i64, jpeg: Vec<u8>) -> CmdResult<()> {
    if jpeg.len() > 2_000_000 {
        return Err("miniatura grande demais".into());
    }
    let dir = media_dir(&app)?;
    let engine = app.state::<AppState>().engine.clone();
    let db = engine.db();
    let m = db.get_media(id).map_err(err)?;
    let thumb = format!("{}.thumb.jpg", m.file);
    std::fs::write(dir.join(&thumb), jpeg).map_err(err)?;
    db.set_media_thumb(id, &thumb).map_err(err)?;
    drop(db);
    changed(&app);
    Ok(())
}

#[tauri::command]
pub fn rename_media(app: AppHandle, id: i64, name: String) -> CmdResult<()> {
    app.state::<AppState>().engine.db().rename_media(id, &name).map_err(err)?;
    changed(&app);
    Ok(())
}

#[tauri::command]
pub fn set_media_flags(app: AppHandle, id: i64, background: bool, looped: bool) -> CmdResult<()> {
    app.state::<AppState>().engine.db().set_media_flags(id, background, looped).map_err(err)?;
    changed(&app);
    Ok(())
}

/// Apaga da biblioteca e do disco. Itens do culto que usam a mídia continuam
/// na lista, mas o telão mostra fundo preto no lugar.
#[tauri::command]
pub fn delete_media(app: AppHandle, id: i64) -> CmdResult<()> {
    let dir = media_dir(&app)?;
    let m = app.state::<AppState>().engine.db().delete_media(id).map_err(err)?;
    let _ = std::fs::remove_file(dir.join(&m.file));
    if let Some(t) = m.thumb {
        let _ = std::fs::remove_file(dir.join(t));
    }
    changed(&app);
    Ok(())
}
