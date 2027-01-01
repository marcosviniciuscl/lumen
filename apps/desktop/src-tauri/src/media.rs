//! Comandos da biblioteca de mídia: copia os arquivos para a pasta de mídia
//! do Lumen e mantém o banco em dia. Os arquivos são servidos às janelas pelo
//! protocolo `asset:` do Tauri (escopo só nessa pasta).

use std::path::{Path, PathBuf};

use lumen_core::engine::Command;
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

/// Fundos prontos da Bíblia (desenhados por `scripts/fundos-biblia.py`): vão
/// dentro do programa e entram na Mídia quando o operador escolhe um. A mesma
/// lista está em `src/lib/backgrounds.ts`. (id, nome, imagem, miniatura)
const BUILTIN_BACKGROUNDS: &[(&str, &str, &[u8], &[u8])] = &[
    ("azul", "Azul sereno", include_bytes!("../fundos/azul.jpg"), include_bytes!("../../src/lib/assets/fundos/azul.jpg")),
    ("raios", "Raios de luz", include_bytes!("../fundos/raios.jpg"), include_bytes!("../../src/lib/assets/fundos/raios.jpg")),
    ("amanhecer", "Amanhecer", include_bytes!("../fundos/amanhecer.jpg"), include_bytes!("../../src/lib/assets/fundos/amanhecer.jpg")),
    ("dourado", "Luzes douradas", include_bytes!("../fundos/dourado.jpg"), include_bytes!("../../src/lib/assets/fundos/dourado.jpg")),
    ("estrelas", "Céu estrelado", include_bytes!("../fundos/estrelas.jpg"), include_bytes!("../../src/lib/assets/fundos/estrelas.jpg")),
    ("pergaminho", "Pergaminho", include_bytes!("../fundos/pergaminho.jpg"), include_bytes!("../../src/lib/assets/fundos/pergaminho.jpg")),
    ("mar", "Mar calmo", include_bytes!("../fundos/mar.jpg"), include_bytes!("../../src/lib/assets/fundos/mar.jpg")),
    ("vinho", "Vinho", include_bytes!("../fundos/vinho.jpg"), include_bytes!("../../src/lib/assets/fundos/vinho.jpg")),
];

/// Põe um fundo pronto na Mídia (se ainda não está) e devolve a imagem.
#[tauri::command]
pub fn builtin_background(app: AppHandle, id: String) -> CmdResult<MediaItem> {
    let (_, name, image, thumb) =
        BUILTIN_BACKGROUNDS.iter().find(|b| b.0 == id).ok_or_else(|| format!("fundo pronto “{id}” não existe"))?;
    let file = format!("fundo-{id}.jpg");
    let dir = media_dir(&app)?;
    let engine = app.state::<AppState>().engine.clone();
    let db = engine.db();
    let existing = db.list_media(MediaFilter::Images, "").map_err(err)?.into_iter().find(|m| m.file == file);
    if let Some(m) = existing {
        // O arquivo pode ter sido apagado à mão: escreve de novo.
        if !dir.join(&file).exists() {
            std::fs::write(dir.join(&file), image).map_err(err)?;
        }
        return Ok(m);
    }
    std::fs::write(dir.join(&file), image).map_err(err)?;
    let thumb_file = format!("{file}.thumb.jpg");
    std::fs::write(dir.join(&thumb_file), thumb).map_err(err)?;
    let m = db.add_media(MediaKind::Image, name, &file, image.len() as u64, false).map_err(err)?;
    db.set_media_info(m.id, &MediaInfo { width: 1920, height: 1080, duration_ms: 0 }).map_err(err)?;
    db.set_media_thumb(m.id, &thumb_file).map_err(err)?;
    let m = db.get_media(m.id).map_err(err)?;
    drop(db);
    tracing::debug!(target: "lumen::config", "fundo pronto na Mídia: {name} ({file})");
    changed(&app);
    Ok(m)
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
    let videos: Vec<i64> = result.added.iter().filter(|m| m.kind == MediaKind::Video).map(|m| m.id).collect();
    if !videos.is_empty() {
        crate::convert::look_at_new(&app, videos);
    }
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

/// Vídeos sem miniatura ou com ela toda preta. No Linux, o quadro do vídeo
/// saía sempre preto (o WebKitGTK não desenha vídeo fora da página); a
/// interface refaz estas uma vez.
#[tauri::command]
pub async fn black_video_thumbs(app: AppHandle) -> CmdResult<Vec<i64>> {
    let dir = media_dir(&app)?;
    let videos = app.state::<AppState>().engine.db().list_media(MediaFilter::Videos, "").map_err(err)?;
    tauri::async_runtime::spawn_blocking(move || {
        videos.into_iter().filter(|m| m.thumb.as_ref().is_none_or(|t| is_black(&dir.join(t)))).map(|m| m.id).collect()
    })
    .await
    .map_err(err)
}

/// A imagem é toda preta (ou não abre)?
fn is_black(path: &std::path::Path) -> bool {
    match image::open(path) {
        Ok(img) => img.to_luma8().pixels().all(|p| p.0[0] <= 8),
        Err(_) => true,
    }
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
    let engine = &app.state::<AppState>().engine;
    engine.db().set_media_flags(id, background, looped).map_err(err)?;
    // Quem já está no culto ou no ar acompanha: senão, marcar "Repetir" num vídeo que já foi
    // projetado não valia, e ele saía do ar no fim.
    for item in &engine.snapshot().service.items {
        if item.media.as_ref().is_some_and(|m| m.id == id && m.looped != looped) {
            engine.apply(Command::SetItemLoop { item: item.id, looped }).map_err(err)?;
        }
    }
    changed(&app);
    Ok(())
}

/// Volume com que entra no ar (`None` = o que estiver no controle). Vale também para quem já está
/// no culto; o que está tocando não muda.
#[tauri::command]
pub fn set_media_volume(app: AppHandle, id: i64, volume: Option<u8>) -> CmdResult<()> {
    let engine = &app.state::<AppState>().engine;
    engine.db().set_media_volume(id, volume).map_err(err)?;
    for item in &engine.snapshot().service.items {
        if item.media.as_ref().is_some_and(|m| m.id == id && m.volume != volume) {
            engine.apply(Command::SetItemVolume { item: item.id, volume }).map_err(err)?;
        }
    }
    changed(&app);
    Ok(())
}

/// Apaga da biblioteca e do disco. Itens do culto que usam a mídia continuam
/// na lista, mas o telão mostra fundo preto no lugar.
#[tauri::command]
pub fn delete_media(app: AppHandle, id: i64) -> CmdResult<()> {
    let dir = media_dir(&app)?;
    crate::convert::cancel_conversion(app.clone(), id);
    let m = app.state::<AppState>().engine.db().delete_media(id).map_err(err)?;
    remove_files(&dir, &m);
    changed(&app);
    Ok(())
}

/// Apaga do disco o arquivo, a miniatura e o original guardado (vídeo convertido).
pub fn remove_files(dir: &Path, m: &MediaItem) {
    for f in [Some(&m.file), m.thumb.as_ref(), m.original.as_ref()].into_iter().flatten() {
        let _ = std::fs::remove_file(dir.join(f));
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn black_thumbs_are_found() {
        let dir = std::env::temp_dir().join(format!("lumen-thumb-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let black = dir.join("preta.jpg");
        let real = dir.join("quadro.jpg");
        image::GrayImage::from_pixel(32, 32, image::Luma([2])).save(&black).unwrap();
        let mut img = image::GrayImage::from_pixel(32, 32, image::Luma([0]));
        img.put_pixel(10, 10, image::Luma([200]));
        img.save(&real).unwrap();
        assert!(super::is_black(&black));
        assert!(!super::is_black(&real), "um ponto claro já não é preta");
        assert!(super::is_black(&dir.join("nao-existe.jpg")), "sem arquivo: refaz");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
