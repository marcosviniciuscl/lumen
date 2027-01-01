//! Biblioteca de mídia: imagens e vídeos copiados para a pasta de mídia do
//! Lumen (`<dados do app>/media`). O banco guarda só o nome do arquivo dentro
//! dessa pasta, para o acervo continuar funcionando se a pasta mudar de lugar
//! (backup, outro computador).

use rusqlite::{params, OptionalExtension, Row};
use serde::{Deserialize, Serialize};

use crate::db::Db;
use crate::{Error, Result};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MediaKind {
    Image,
    Video,
    /// Música/áudio: só toca, não muda o telão.
    Audio,
}

impl MediaKind {
    pub fn as_str(self) -> &'static str {
        match self {
            MediaKind::Image => "image",
            MediaKind::Video => "video",
            MediaKind::Audio => "audio",
        }
    }

    fn parse(s: &str) -> Self {
        match s {
            "video" => MediaKind::Video,
            "audio" => MediaKind::Audio,
            _ => MediaKind::Image,
        }
    }

    /// Tipo pelo nome do arquivo. `None` para formatos que não abrimos.
    pub fn from_path(path: &str) -> Option<Self> {
        let ext = path.rsplit('.').next()?.to_lowercase();
        match ext.as_str() {
            "jpg" | "jpeg" | "png" | "webp" | "gif" | "bmp" | "avif" => Some(MediaKind::Image),
            "mp4" | "m4v" | "webm" | "mov" | "mkv" | "ogv" => Some(MediaKind::Video),
            "mp3" | "wav" | "ogg" | "oga" | "m4a" | "aac" | "flac" | "opus" => Some(MediaKind::Audio),
            _ => None,
        }
    }
}

/// Extensões aceitas, para o seletor de arquivos.
pub const IMAGE_EXTS: &[&str] = &["jpg", "jpeg", "png", "webp", "gif", "bmp", "avif"];
pub const VIDEO_EXTS: &[&str] = &["mp4", "m4v", "webm", "mov", "mkv", "ogv"];
pub const AUDIO_EXTS: &[&str] = &["mp3", "wav", "ogg", "oga", "m4a", "aac", "flac", "opus"];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MediaItem {
    pub id: i64,
    pub kind: MediaKind,
    /// Nome mostrado (o nome original do arquivo, sem extensão).
    pub name: String,
    /// Arquivo dentro da pasta de mídia.
    pub file: String,
    /// Miniatura (jpg) dentro da pasta de mídia, se já foi gerada.
    #[serde(default)]
    pub thumb: Option<String>,
    #[serde(default)]
    pub width: u32,
    #[serde(default)]
    pub height: u32,
    /// Duração dos vídeos.
    #[serde(default)]
    pub duration_ms: u64,
    #[serde(default)]
    pub size_bytes: u64,
    /// Aparece na biblioteca de fundos.
    #[serde(default)]
    pub background: bool,
    /// Vídeo recomeça sozinho ao terminar.
    #[serde(default)]
    pub looped: bool,
    /// Formato da imagem do vídeo, como o ffmpeg chama ("h264", "av1"…); vazio = ainda não visto.
    #[serde(default)]
    pub codec: String,
    /// Vídeo num formato que as placas de vídeo comuns não ajudam a tocar (`heavy_codec`).
    #[serde(default)]
    pub heavy: bool,
    /// Convertido: o arquivo de antes, guardado para poder voltar.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub original: Option<String>,
    /// Volume com que entra no ar (0–100), escolhido no Visualizar. `None`: o do controle.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub volume: Option<u8>,
}

/// H.264, HEVC e VP9 tocam com a ajuda da placa de vídeo em quase todo computador; o resto (AV1,
/// por exemplo) fica com o processador.
pub fn heavy_codec(codec: &str) -> bool {
    !matches!(codec, "" | "?" | "h264" | "hevc" | "vp9")
}

/// Dados que a interface descobre ao abrir o arquivo (tamanho, duração).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct MediaInfo {
    pub width: u32,
    pub height: u32,
    pub duration_ms: u64,
}

pub const SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS media (
    id          INTEGER PRIMARY KEY,
    kind        TEXT    NOT NULL,
    name        TEXT    NOT NULL,
    file        TEXT    NOT NULL UNIQUE,
    thumb       TEXT,
    width       INTEGER NOT NULL DEFAULT 0,
    height      INTEGER NOT NULL DEFAULT 0,
    duration_ms INTEGER NOT NULL DEFAULT 0,
    size_bytes  INTEGER NOT NULL DEFAULT 0,
    background  INTEGER NOT NULL DEFAULT 0,
    looped      INTEGER NOT NULL DEFAULT 0,
    added_at    INTEGER NOT NULL DEFAULT (unixepoch()),
    codec       TEXT    NOT NULL DEFAULT '',
    original    TEXT,
    volume      INTEGER
);
"#;

const COLS: &str = "id, kind, name, file, thumb, width, height, duration_ms, size_bytes, background, looped, codec, original, volume";

fn row(r: &Row) -> rusqlite::Result<MediaItem> {
    let codec: String = r.get(11)?;
    Ok(MediaItem {
        id: r.get(0)?,
        kind: MediaKind::parse(&r.get::<_, String>(1)?),
        name: r.get(2)?,
        file: r.get(3)?,
        thumb: r.get(4)?,
        width: r.get(5)?,
        height: r.get(6)?,
        duration_ms: r.get::<_, i64>(7)? as u64,
        size_bytes: r.get::<_, i64>(8)? as u64,
        background: r.get(9)?,
        looped: r.get(10)?,
        heavy: heavy_codec(&codec),
        codec,
        original: r.get(12)?,
        volume: r.get::<_, Option<i64>>(13)?.map(|v| v.clamp(0, 100) as u8),
    })
}

/// Filtro da listagem.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MediaFilter {
    #[default]
    All,
    Images,
    Videos,
    Audios,
    Backgrounds,
}

impl Db {
    pub fn add_media(&self, kind: MediaKind, name: &str, file: &str, size_bytes: u64, background: bool) -> Result<MediaItem> {
        // Vídeo de fundo normalmente fica em loop.
        let looped = background && kind == MediaKind::Video;
        self.conn().execute(
            "INSERT INTO media(kind, name, file, size_bytes, background, looped) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![kind.as_str(), name.trim(), file, size_bytes as i64, background, looped],
        )?;
        self.get_media(self.conn().last_insert_rowid())
    }

    pub fn get_media(&self, id: i64) -> Result<MediaItem> {
        self.conn()
            .query_row(&format!("SELECT {COLS} FROM media WHERE id = ?1"), [id], row)
            .optional()?
            .ok_or_else(|| Error::NotFound(format!("mídia {id}")))
    }

    pub fn list_media(&self, filter: MediaFilter, query: &str) -> Result<Vec<MediaItem>> {
        let cond = match filter {
            MediaFilter::All => "1",
            MediaFilter::Images => "kind = 'image'",
            MediaFilter::Videos => "kind = 'video'",
            MediaFilter::Audios => "kind = 'audio'",
            MediaFilter::Backgrounds => "background = 1",
        };
        let like = format!("%{}%", query.trim().to_lowercase());
        let mut st = self.conn().prepare(&format!(
            "SELECT {COLS} FROM media WHERE {cond} AND lower(name) LIKE ?1 ORDER BY added_at DESC, id DESC"
        ))?;
        let v = st.query_map([like], row)?.collect::<std::result::Result<Vec<_>, _>>()?;
        Ok(v)
    }

    /// Arquivo já enviado antes (mesmo tipo, nome e tamanho): o celular usa
    /// para não mandar de novo o que o computador já tem.
    pub fn find_media(&self, kind: MediaKind, name: &str, size_bytes: u64) -> Result<Option<MediaItem>> {
        Ok(self
            .conn()
            .query_row(
                &format!("SELECT {COLS} FROM media WHERE kind = ?1 AND name = ?2 AND size_bytes = ?3 ORDER BY id DESC LIMIT 1"),
                params![kind.as_str(), name.trim(), size_bytes as i64],
                row,
            )
            .optional()?)
    }

    pub fn set_media_info(&self, id: i64, info: &MediaInfo) -> Result<()> {
        self.conn().execute(
            "UPDATE media SET width = ?2, height = ?3, duration_ms = ?4 WHERE id = ?1",
            params![id, info.width, info.height, info.duration_ms as i64],
        )?;
        Ok(())
    }

    /// Formato do vídeo ("?" = o ffmpeg não reconheceu).
    pub fn set_media_codec(&self, id: i64, codec: &str) -> Result<()> {
        self.conn().execute("UPDATE media SET codec = ?2 WHERE id = ?1", params![id, codec])?;
        Ok(())
    }

    /// O vídeo passa a usar outro arquivo: o convertido (`original` = o de antes) ou, de volta, o
    /// original (`None`). Nome, miniatura, repetição e lugar na biblioteca ficam.
    pub fn swap_media_file(&self, id: i64, file: &str, codec: &str, size_bytes: u64, original: Option<&str>) -> Result<()> {
        self.conn().execute(
            "UPDATE media SET file = ?2, codec = ?3, size_bytes = ?4, original = ?5 WHERE id = ?1",
            params![id, file, codec, size_bytes as i64, original],
        )?;
        Ok(())
    }

    /// O original de um vídeo convertido foi apagado.
    pub fn forget_media_original(&self, id: i64) -> Result<()> {
        self.conn().execute("UPDATE media SET original = NULL WHERE id = ?1", [id])?;
        Ok(())
    }

    pub fn set_media_thumb(&self, id: i64, thumb: &str) -> Result<()> {
        self.conn().execute("UPDATE media SET thumb = ?2 WHERE id = ?1", params![id, thumb])?;
        Ok(())
    }

    pub fn rename_media(&self, id: i64, name: &str) -> Result<()> {
        let name = name.trim();
        if name.is_empty() {
            return Err(Error::Invalid("o nome não pode ficar vazio".into()));
        }
        self.conn().execute("UPDATE media SET name = ?2 WHERE id = ?1", params![id, name])?;
        Ok(())
    }

    pub fn set_media_flags(&self, id: i64, background: bool, looped: bool) -> Result<()> {
        self.conn()
            .execute("UPDATE media SET background = ?2, looped = ?3 WHERE id = ?1", params![id, background, looped])?;
        Ok(())
    }

    pub fn set_media_volume(&self, id: i64, volume: Option<u8>) -> Result<()> {
        self.conn().execute("UPDATE media SET volume = ?2 WHERE id = ?1", params![id, volume.map(|v| v.min(100) as i64)])?;
        Ok(())
    }

    /// Apaga do banco e devolve o item (para quem chamou apagar os arquivos).
    pub fn delete_media(&self, id: i64) -> Result<MediaItem> {
        let m = self.get_media(id)?;
        self.conn().execute("DELETE FROM media WHERE id = ?1", [id])?;
        Ok(m)
    }
}

const PHONE_KEY: &str = "media.from_phone";

/// Arquivo que chegou de um celular (para apagar depois do prazo de
/// Controle remoto › "Guardar mídia enviada por").
#[derive(Debug, Clone, Serialize, Deserialize)]
struct FromPhone {
    id: i64,
    at_ms: u64,
}

fn phone_list(db: &Db) -> Vec<FromPhone> {
    db.setting(PHONE_KEY).ok().flatten().and_then(|j| serde_json::from_str(&j).ok()).unwrap_or_default()
}

/// Anota que a mídia veio de um celular agora.
pub fn mark_from_phone(db: &Db, id: i64, now_ms: u64) -> Result<()> {
    let mut list = phone_list(db);
    list.push(FromPhone { id, at_ms: now_ms });
    db.set_setting(PHONE_KEY, &serde_json::to_string(&list)?)
}

/// Tira da biblioteca a mídia do celular mais velha que `keep_days` (0 =
/// guarda sempre), menos a que está em uso. Devolve o que saiu, para o
/// chamador apagar os arquivos.
pub fn expire_phone_media(db: &Db, keep_days: u32, now_ms: u64, in_use: &std::collections::HashSet<i64>) -> Result<Vec<MediaItem>> {
    let list = phone_list(db);
    if keep_days == 0 || list.is_empty() {
        return Ok(vec![]);
    }
    let limit = now_ms.saturating_sub(keep_days as u64 * 86_400_000);
    let mut keep = vec![];
    let mut gone = vec![];
    for f in list {
        if f.at_ms >= limit || in_use.contains(&f.id) {
            keep.push(f);
        } else if let Ok(m) = db.delete_media(f.id) {
            gone.push(m);
        }
    }
    db.set_setting(PHONE_KEY, &serde_json::to_string(&keep)?)?;
    Ok(gone)
}

/// Nome mostrado a partir do caminho original: "Fundo Azul.mp4" → "Fundo Azul".
pub fn display_name(path: &str) -> String {
    let base = path.rsplit(['/', '\\']).next().unwrap_or(path);
    match base.rsplit_once('.') {
        Some((n, _)) if !n.is_empty() => n.to_string(),
        _ => base.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kinds_from_path() {
        assert_eq!(MediaKind::from_path("C:\\Fotos\\Culto.JPG"), Some(MediaKind::Image));
        assert_eq!(MediaKind::from_path("/home/x/fundo.mp4"), Some(MediaKind::Video));
        assert_eq!(MediaKind::from_path("planilha.xlsx"), None);
        assert_eq!(MediaKind::from_path("Hino 1.MP3"), Some(MediaKind::Audio));
        assert_eq!(display_name("C:\\Vídeos\\Fundo Azul.mp4"), "Fundo Azul");
        assert_eq!(display_name("/a/b/.oculto"), ".oculto");
    }

    #[test]
    fn library_crud_and_filters() {
        let db = Db::open_in_memory().unwrap();
        let img = db.add_media(MediaKind::Image, "Foto", "a.jpg", 10, false).unwrap();
        let vid = db.add_media(MediaKind::Video, "Fundo", "b.mp4", 20, true).unwrap();
        assert!(vid.looped, "vídeo de fundo começa em loop");
        assert!(!img.looped);

        assert_eq!(db.list_media(MediaFilter::All, "").unwrap().len(), 2);
        assert_eq!(db.list_media(MediaFilter::Images, "").unwrap()[0].id, img.id);
        assert_eq!(db.list_media(MediaFilter::Videos, "").unwrap()[0].id, vid.id);
        assert_eq!(db.list_media(MediaFilter::Backgrounds, "").unwrap()[0].id, vid.id);
        assert_eq!(db.list_media(MediaFilter::All, "fot").unwrap().len(), 1);
        assert_eq!(db.find_media(MediaKind::Image, "Foto", 10).unwrap().map(|m| m.id), Some(img.id));
        assert!(db.find_media(MediaKind::Image, "Foto", 11).unwrap().is_none(), "tamanho diferente é outro arquivo");
        assert!(db.find_media(MediaKind::Video, "Foto", 10).unwrap().is_none());

        db.set_media_info(vid.id, &MediaInfo { width: 1920, height: 1080, duration_ms: 15_000 }).unwrap();
        db.set_media_thumb(vid.id, "b.mp4.jpg").unwrap();
        db.rename_media(vid.id, "Fundo azul").unwrap();
        db.set_media_flags(img.id, true, false).unwrap();
        let v = db.get_media(vid.id).unwrap();
        assert_eq!((v.width, v.duration_ms, v.thumb.as_deref(), v.name.as_str()), (1920, 15_000, Some("b.mp4.jpg"), "Fundo azul"));
        assert_eq!(db.list_media(MediaFilter::Backgrounds, "").unwrap().len(), 2);

        assert!(db.rename_media(img.id, "  ").is_err());
        assert_eq!(db.delete_media(img.id).unwrap().file, "a.jpg");
        assert!(db.get_media(img.id).is_err());
    }

    #[test]
    fn converted_video_keeps_its_place_and_the_original() {
        let db = Db::open_in_memory().unwrap();
        let v = db.add_media(MediaKind::Video, "Testemunho", "a.webm", 20, false).unwrap();
        assert!(v.codec.is_empty() && !v.heavy, "ainda não visto: não oferece converter");
        db.set_media_codec(v.id, "av1").unwrap();
        assert!(db.get_media(v.id).unwrap().heavy);
        db.swap_media_file(v.id, "b.mp4", "h264", 50, Some("a.webm")).unwrap();
        let c = db.get_media(v.id).unwrap();
        assert_eq!((c.name.as_str(), c.file.as_str(), c.original.as_deref(), c.size_bytes, c.heavy), ("Testemunho", "b.mp4", Some("a.webm"), 50, false));
        db.forget_media_original(v.id).unwrap();
        assert!(db.get_media(v.id).unwrap().original.is_none());
        for (codec, heavy) in [("hevc", false), ("vp9", false), ("?", false), ("av1", true), ("mpeg2video", true)] {
            assert_eq!(heavy_codec(codec), heavy, "{codec}");
        }
    }

    #[test]
    fn phone_media_expires_after_keep_days() {
        let db = Db::open_in_memory().unwrap();
        let old = db.add_media(MediaKind::Image, "velha", "a.jpg", 1, false).unwrap();
        let used = db.add_media(MediaKind::Image, "em uso", "b.jpg", 1, false).unwrap();
        let new = db.add_media(MediaKind::Image, "nova", "c.jpg", 1, false).unwrap();
        let day = 86_400_000;
        mark_from_phone(&db, old.id, 0).unwrap();
        mark_from_phone(&db, used.id, 0).unwrap();
        mark_from_phone(&db, new.id, 40 * day).unwrap();
        let in_use = [used.id].into_iter().collect();
        assert!(expire_phone_media(&db, 0, 41 * day, &in_use).unwrap().is_empty(), "0 = sempre");
        let gone = expire_phone_media(&db, 30, 41 * day, &in_use).unwrap();
        assert_eq!(gone.iter().map(|m| m.name.as_str()).collect::<Vec<_>>(), vec!["velha"]);
        assert!(db.get_media(used.id).is_ok() && db.get_media(new.id).is_ok());
    }
}
