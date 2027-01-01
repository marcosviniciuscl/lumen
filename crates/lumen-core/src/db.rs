//! Banco SQLite: músicas (com busca FTS5 sem acento), Bíblias e configurações.

use crate::bible::JsonBook;
use crate::model::{BibleVersion, Song, SongSummary, Verse};
use crate::reference::Reference;
use crate::Result;
use rusqlite::{params, Connection, OptionalExtension};
use std::path::Path;

pub struct Db {
    conn: Connection,
}

const SCHEMA: &str = r#"
PRAGMA journal_mode = WAL;
PRAGMA foreign_keys = ON;

CREATE TABLE IF NOT EXISTS songs (
    id         INTEGER PRIMARY KEY,
    title      TEXT NOT NULL,
    artist     TEXT NOT NULL DEFAULT '',
    key        TEXT NOT NULL DEFAULT '',
    ccli       TEXT NOT NULL DEFAULT '',
    lyrics     TEXT NOT NULL DEFAULT '',
    updated_at INTEGER NOT NULL DEFAULT (unixepoch()),
    bpm        INTEGER NOT NULL DEFAULT 0
);

CREATE VIRTUAL TABLE IF NOT EXISTS songs_fts USING fts5(
    title, artist, lyrics,
    content = 'songs', content_rowid = 'id',
    tokenize = 'unicode61 remove_diacritics 2'
);

CREATE TRIGGER IF NOT EXISTS songs_ai AFTER INSERT ON songs BEGIN
    INSERT INTO songs_fts(rowid, title, artist, lyrics) VALUES (new.id, new.title, new.artist, new.lyrics);
END;
CREATE TRIGGER IF NOT EXISTS songs_ad AFTER DELETE ON songs BEGIN
    INSERT INTO songs_fts(songs_fts, rowid, title, artist, lyrics) VALUES ('delete', old.id, old.title, old.artist, old.lyrics);
END;
CREATE TRIGGER IF NOT EXISTS songs_au AFTER UPDATE ON songs BEGIN
    INSERT INTO songs_fts(songs_fts, rowid, title, artist, lyrics) VALUES ('delete', old.id, old.title, old.artist, old.lyrics);
    INSERT INTO songs_fts(rowid, title, artist, lyrics) VALUES (new.id, new.title, new.artist, new.lyrics);
END;

CREATE TABLE IF NOT EXISTS bible_versions (
    abbrev    TEXT PRIMARY KEY,
    name      TEXT NOT NULL,
    copyright TEXT NOT NULL DEFAULT '',
    builtin   INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS verses (
    version TEXT    NOT NULL REFERENCES bible_versions(abbrev) ON DELETE CASCADE,
    book    INTEGER NOT NULL,
    chapter INTEGER NOT NULL,
    verse   INTEGER NOT NULL,
    text    TEXT    NOT NULL,
    PRIMARY KEY (version, book, chapter, verse)
) WITHOUT ROWID;

CREATE TABLE IF NOT EXISTS settings (
    key   TEXT PRIMARY KEY,
    value TEXT NOT NULL
);
"#;

/// Bancos criados antes das colunas novas.
fn migrate(conn: &Connection) -> Result<()> {
    let cols: Vec<String> = conn
        .prepare("SELECT name FROM pragma_table_info('bible_versions')")?
        .query_map([], |r| r.get(0))?
        .collect::<std::result::Result<_, _>>()?;
    if !cols.iter().any(|c| c == "copyright") {
        conn.execute_batch("ALTER TABLE bible_versions ADD COLUMN copyright TEXT NOT NULL DEFAULT ''")?;
    }
    if !cols.iter().any(|c| c == "builtin") {
        conn.execute_batch("ALTER TABLE bible_versions ADD COLUMN builtin INTEGER NOT NULL DEFAULT 0")?;
    }
    let song_cols: Vec<String> = conn
        .prepare("SELECT name FROM pragma_table_info('songs')")?
        .query_map([], |r| r.get(0))?
        .collect::<std::result::Result<_, _>>()?;
    if !song_cols.iter().any(|c| c == "bpm") {
        conn.execute_batch("ALTER TABLE songs ADD COLUMN bpm INTEGER NOT NULL DEFAULT 0")?;
    }
    let media_cols: Vec<String> = conn
        .prepare("SELECT name FROM pragma_table_info('media')")?
        .query_map([], |r| r.get(0))?
        .collect::<std::result::Result<_, _>>()?;
    if !media_cols.iter().any(|c| c == "codec") {
        conn.execute_batch("ALTER TABLE media ADD COLUMN codec TEXT NOT NULL DEFAULT ''; ALTER TABLE media ADD COLUMN original TEXT;")?;
    }
    if !media_cols.iter().any(|c| c == "volume") {
        conn.execute_batch("ALTER TABLE media ADD COLUMN volume INTEGER")?;
    }
    Ok(())
}

impl Db {
    pub fn open(path: &Path) -> Result<Self> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let conn = Connection::open(path)?;
        conn.execute_batch(SCHEMA)?;
        conn.execute_batch(crate::media::SCHEMA)?;
        conn.execute_batch(crate::present::SCHEMA)?;
        migrate(&conn)?;
        Ok(Self { conn })
    }

    pub fn open_in_memory() -> Result<Self> {
        let conn = Connection::open_in_memory()?;
        conn.execute_batch(SCHEMA)?;
        conn.execute_batch(crate::media::SCHEMA)?;
        conn.execute_batch(crate::present::SCHEMA)?;
        Ok(Self { conn })
    }

    /// Cópia consistente do banco inteiro em `path` (que não pode existir).
    pub fn backup_to(&self, path: &Path) -> Result<()> {
        self.conn().execute("VACUUM INTO ?1", [path.to_string_lossy()])?;
        Ok(())
    }

    /// Confere se o arquivo é um banco do Lumen (para restaurar).
    pub fn is_lumen_db(path: &Path) -> bool {
        Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
            .and_then(|c| c.query_row("SELECT count(*) FROM sqlite_master WHERE type='table' AND name IN ('settings','songs')", [], |r| r.get::<_, i64>(0)))
            .is_ok_and(|n| n == 2)
    }

    pub(crate) fn conn(&self) -> &Connection {
        &self.conn
    }

    // ---------- Músicas ----------

    pub fn song_count(&self) -> Result<i64> {
        Ok(self.conn.query_row("SELECT count(*) FROM songs", [], |r| r.get(0))?)
    }

    /// Cria (id == 0) ou atualiza uma música. Devolve o id.
    pub fn save_song(&self, song: &Song) -> Result<i64> {
        if song.title.trim().is_empty() {
            return Err(crate::Error::Invalid("a música precisa de um título".into()));
        }
        if song.id == 0 {
            self.conn.execute(
                "INSERT INTO songs(title, artist, key, ccli, lyrics, bpm) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![song.title.trim(), song.artist.trim(), song.key.trim(), song.ccli.trim(), song.lyrics, song.bpm],
            )?;
            Ok(self.conn.last_insert_rowid())
        } else {
            let n = self.conn.execute(
                "UPDATE songs SET title=?2, artist=?3, key=?4, ccli=?5, lyrics=?6, bpm=?7, updated_at=unixepoch() WHERE id=?1",
                params![song.id, song.title.trim(), song.artist.trim(), song.key.trim(), song.ccli.trim(), song.lyrics, song.bpm],
            )?;
            if n == 0 {
                return Err(crate::Error::NotFound(format!("música {}", song.id)));
            }
            Ok(song.id)
        }
    }

    pub fn delete_song(&self, id: i64) -> Result<()> {
        self.conn.execute("DELETE FROM songs WHERE id = ?1", [id])?;
        Ok(())
    }

    pub fn get_song(&self, id: i64) -> Result<Song> {
        self.conn
            .query_row(
                "SELECT id, title, artist, key, ccli, lyrics, bpm FROM songs WHERE id = ?1",
                [id],
                |r| {
                    Ok(Song {
                        id: r.get(0)?,
                        title: r.get(1)?,
                        artist: r.get(2)?,
                        key: r.get(3)?,
                        ccli: r.get(4)?,
                        lyrics: r.get(5)?,
                        bpm: r.get(6)?,
                    })
                },
            )
            .optional()?
            .ok_or_else(|| crate::Error::NotFound(format!("música {id}")))
    }

    /// Busca por título, artista ou trecho da letra, sem ligar para acentos.
    /// Consulta vazia lista em ordem alfabética.
    pub fn search_songs(&self, query: &str, limit: usize) -> Result<Vec<SongSummary>> {
        let map = |r: &rusqlite::Row| {
            Ok(SongSummary { id: r.get(0)?, title: r.get(1)?, artist: r.get(2)?, key: r.get(3)? })
        };
        let fts = fts_query(query);
        let rows = if fts.is_empty() {
            let mut st = self.conn.prepare(
                "SELECT id, title, artist, key FROM songs ORDER BY title COLLATE NOCASE LIMIT ?1",
            )?;
            let v = st.query_map([limit as i64], map)?.collect::<std::result::Result<Vec<_>, _>>()?;
            v
        } else {
            // Peso maior para título e artista do que para a letra.
            let mut st = self.conn.prepare(
                "SELECT s.id, s.title, s.artist, s.key FROM songs_fts f
                 JOIN songs s ON s.id = f.rowid
                 WHERE songs_fts MATCH ?1
                 ORDER BY bm25(songs_fts, 10.0, 5.0, 1.0)
                 LIMIT ?2",
            )?;
            let v = st.query_map(params![fts, limit as i64], map)?.collect::<std::result::Result<Vec<_>, _>>()?;
            v
        };
        Ok(rows)
    }

    // ---------- Bíblia ----------

    pub fn bible_versions(&self) -> Result<Vec<BibleVersion>> {
        let mut st = self.conn.prepare(
            "SELECT abbrev, name, copyright, builtin FROM bible_versions ORDER BY builtin DESC, abbrev",
        )?;
        let v = st
            .query_map([], |r| {
                Ok(BibleVersion { abbrev: r.get(0)?, name: r.get(1)?, copyright: r.get(2)?, builtin: r.get(3)? })
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        Ok(v)
    }

    pub fn has_bible(&self, abbrev: &str) -> Result<bool> {
        Ok(self
            .conn
            .query_row("SELECT 1 FROM bible_versions WHERE abbrev = ?1", [abbrev.to_uppercase()], |_| Ok(()))
            .optional()?
            .is_some())
    }

    /// Siglas de Bíblias embutidas que o usuário apagou (não reinstalar).
    fn removed_builtins(&self) -> Result<Vec<String>> {
        Ok(self.setting("bible_removed")?.and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default())
    }

    pub fn builtin_removed(&self, abbrev: &str) -> Result<bool> {
        Ok(self.removed_builtins()?.iter().any(|a| a == abbrev))
    }

    pub fn delete_bible(&mut self, abbrev: &str) -> Result<()> {
        let abbrev = abbrev.to_uppercase();
        let builtin: Option<bool> = self
            .conn
            .query_row("SELECT builtin FROM bible_versions WHERE abbrev = ?1", [&abbrev], |r| r.get(0))
            .optional()?;
        let tx = self.conn.transaction()?;
        tx.execute("DELETE FROM verses WHERE version = ?1", [&abbrev])?;
        tx.execute("DELETE FROM bible_versions WHERE abbrev = ?1", [&abbrev])?;
        tx.commit()?;
        if builtin == Some(true) {
            let mut list = self.removed_builtins()?;
            list.push(abbrev);
            self.set_setting("bible_removed", &serde_json::to_string(&list)?)?;
        }
        Ok(())
    }

    /// Importa (ou substitui) uma versão a partir de um arquivo JSON já lido.
    pub fn import_bible(&mut self, abbrev: &str, name: &str, books: &[JsonBook]) -> Result<usize> {
        let mut verses = Vec::with_capacity(31_200);
        for (bi, b) in books.iter().enumerate() {
            for (ci, chapter) in b.chapters.iter().enumerate() {
                for (vi, text) in chapter.iter().enumerate() {
                    verses.push((bi as u8 + 1, ci as u16 + 1, vi as u16 + 1, text.clone()));
                }
            }
        }
        self.import_verses(abbrev, name, "", false, &verses)
    }

    /// Importa (ou substitui) uma versão inteira numa transação.
    /// `verses`: (livro 1–66, capítulo, versículo, texto). Textos vazios são
    /// ignorados (algumas traduções juntam versículos).
    pub fn import_verses(
        &mut self,
        abbrev: &str,
        name: &str,
        copyright: &str,
        builtin: bool,
        verses: &[(u8, u16, u16, String)],
    ) -> Result<usize> {
        let abbrev = abbrev.trim().to_uppercase();
        if abbrev.is_empty() {
            return Err(crate::Error::Invalid("informe a sigla da versão (ex.: ARA)".into()));
        }
        let tx = self.conn.transaction()?;
        tx.execute("DELETE FROM verses WHERE version = ?1", [&abbrev])?;
        tx.execute("DELETE FROM bible_versions WHERE abbrev = ?1", [&abbrev])?;
        tx.execute(
            "INSERT INTO bible_versions(abbrev, name, copyright, builtin) VALUES (?1, ?2, ?3, ?4)",
            params![abbrev, name.trim(), copyright, builtin],
        )?;
        let mut count = 0;
        {
            let mut st = tx.prepare(
                "INSERT OR REPLACE INTO verses(version, book, chapter, verse, text) VALUES (?1, ?2, ?3, ?4, ?5)",
            )?;
            for (b, c, v, text) in verses {
                let text = text.trim();
                if text.is_empty() || !(1..=66).contains(b) {
                    continue;
                }
                st.execute(params![abbrev, b, c, v, text])?;
                count += 1;
            }
        }
        tx.commit()?;
        Ok(count)
    }

    /// Versículos de uma referência. Sem versículo: capítulo inteiro.
    pub fn verses(&self, version: &str, r: &Reference) -> Result<Vec<Verse>> {
        let start = r.verse_start.unwrap_or(1) as i64;
        let end = match (r.verse_start, r.verse_end) {
            (Some(_), Some(e)) => e as i64,
            (Some(s), None) => s as i64,
            (None, _) => i64::MAX,
        };
        let mut st = self.conn.prepare(
            "SELECT book, chapter, verse, text FROM verses
             WHERE version = ?1 AND book = ?2 AND chapter = ?3 AND verse BETWEEN ?4 AND ?5
             ORDER BY verse",
        )?;
        let v = st
            .query_map(params![version.to_uppercase(), r.book, r.chapter, start, end], |row| {
                Ok(Verse { book: row.get(0)?, chapter: row.get(1)?, verse: row.get(2)?, text: row.get(3)? })
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        Ok(v)
    }

    pub fn chapter_count(&self, version: &str, book: u8) -> Result<u16> {
        Ok(self.conn.query_row(
            "SELECT coalesce(max(chapter), 0) FROM verses WHERE version = ?1 AND book = ?2",
            params![version.to_uppercase(), book],
            |r| r.get(0),
        )?)
    }

    // ---------- Configurações ----------

    pub fn setting(&self, key: &str) -> Result<Option<String>> {
        Ok(self
            .conn
            .query_row("SELECT value FROM settings WHERE key = ?1", [key], |r| r.get(0))
            .optional()?)
    }

    pub fn set_setting(&self, key: &str, value: &str) -> Result<()> {
        self.conn.execute(
            "INSERT INTO settings(key, value) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![key, value],
        )?;
        Ok(())
    }
}

/// Transforma o que o usuário digitou numa consulta FTS5 segura:
/// cada palavra vira um prefixo entre aspas ("grand"* "senh"*).
fn fts_query(input: &str) -> String {
    input
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(|w| format!("\"{w}\"*"))
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bible::JsonBook;

    fn song(title: &str, artist: &str, lyrics: &str) -> Song {
        Song { title: title.into(), artist: artist.into(), lyrics: lyrics.into(), ..Default::default() }
    }

    #[test]
    fn old_media_table_gains_the_new_columns() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("lumen.db");
        let old = Connection::open(&path).unwrap();
        old.execute_batch(
            "CREATE TABLE media (id INTEGER PRIMARY KEY, kind TEXT NOT NULL, name TEXT NOT NULL, file TEXT NOT NULL UNIQUE,
             thumb TEXT, width INTEGER NOT NULL DEFAULT 0, height INTEGER NOT NULL DEFAULT 0, duration_ms INTEGER NOT NULL DEFAULT 0,
             size_bytes INTEGER NOT NULL DEFAULT 0, background INTEGER NOT NULL DEFAULT 0, looped INTEGER NOT NULL DEFAULT 0,
             added_at INTEGER NOT NULL DEFAULT (unixepoch()));
             INSERT INTO media(kind, name, file) VALUES ('video', 'Antigo', 'a.mp4');",
        )
        .unwrap();
        drop(old);
        for _ in 0..2 {
            let db = Db::open(&path).unwrap();
            let m = &db.list_media(crate::media::MediaFilter::All, "").unwrap()[0];
            assert_eq!((m.name.as_str(), m.codec.as_str(), m.original.as_deref(), m.volume), ("Antigo", "", None, None));
        }
    }

    #[test]
    fn song_crud_and_accent_insensitive_search() {
        let db = Db::open_in_memory().unwrap();
        let a = db.save_song(&song("Canção da Manhã", "Exemplo", "Louvarei ao Senhor")).unwrap();
        db.save_song(&song("Outra", "Fulano", "nada a ver")).unwrap();

        assert_eq!(db.search_songs("cancao", 10).unwrap()[0].id, a);
        assert_eq!(db.search_songs("LOUVA", 10).unwrap()[0].id, a);
        assert_eq!(db.search_songs("", 10).unwrap().len(), 2);

        let mut s = db.get_song(a).unwrap();
        s.title = "Novo título".into();
        db.save_song(&s).unwrap();
        assert!(db.search_songs("manha", 10).unwrap().is_empty());
        assert_eq!(db.search_songs("novo", 10).unwrap()[0].id, a);

        db.delete_song(a).unwrap();
        assert!(db.get_song(a).is_err());
        assert!(db.search_songs("novo", 10).unwrap().is_empty());
    }

    #[test]
    fn search_handles_weird_input() {
        let db = Db::open_in_memory().unwrap();
        db.save_song(&song("Teste", "", "")).unwrap();
        assert!(db.search_songs("\"* OR (", 10).is_ok());
    }

    #[test]
    fn bible_import_and_lookup() {
        let mut db = Db::open_in_memory().unwrap();
        let mut books: Vec<JsonBook> =
            (0..66).map(|_| JsonBook { name: None, chapters: vec![vec!["x".into()]] }).collect();
        books[18].chapters = vec![vec![]; 23];
        books[18].chapters[22] = (1..=6).map(|i| format!("verso {i}")).collect();
        db.import_bible("tst", "Teste", &books).unwrap();

        let r = crate::reference::parse("sl 23 2-4").unwrap();
        let v = db.verses("TST", &r).unwrap();
        assert_eq!(v.iter().map(|v| v.verse).collect::<Vec<_>>(), vec![2, 3, 4]);
        assert_eq!(v[0].text, "verso 2");

        let whole = db.verses("tst", &crate::reference::parse("sl 23").unwrap()).unwrap();
        assert_eq!(whole.len(), 6);
        assert_eq!(db.chapter_count("tst", 19).unwrap(), 23);
        assert_eq!(db.bible_versions().unwrap()[0].abbrev, "TST");
    }
}
