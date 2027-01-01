//! Núcleo do Lumen.
//!
//! Tudo que não depende de interface fica aqui: modelo de dados, banco de dados
//! (SQLite + FTS5), parser de letras, Bíblia e referência, e o [`Engine`], que é
//! a fonte da verdade do estado ao vivo. A interface do operador, o servidor de
//! rede e os telões apenas enviam [`Command`]s e observam [`LiveState`].

pub mod bible;
pub mod chords;
pub mod builtin;
pub mod mysql_bible;
pub mod db;
pub mod engine;
pub mod interactive;
pub mod media;
pub mod mixer;
pub mod model;
pub mod pairing;
pub mod perf;
pub mod present;
pub mod reference;
pub mod remote;
pub mod scenes;
pub mod settings;
pub mod song;
pub mod style;
pub mod stage;
pub mod text;
pub mod tools;

pub use db::Db;
pub use media::{MediaFilter, MediaInfo, MediaItem, MediaKind};
pub use engine::{Command, Engine};
pub use model::*;
pub use pairing::Pairing;
pub use perf::{PerfSettings, Profile};
pub use settings::GeneralSettings;
pub use style::TextStyle;
pub use stage::{OutputConfig, OutputLayers, OutputRole, ServiceStats, Stage, StageMessage, Timer};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("banco de dados: {0}")]
    Db(#[from] rusqlite::Error),
    #[error("json: {0}")]
    Json(#[from] serde_json::Error),
    #[error("arquivo: {0}")]
    Io(#[from] std::io::Error),
    #[error("referência bíblica inválida: {0}")]
    BadReference(String),
    #[error("não encontrado: {0}")]
    NotFound(String),
    #[error("{0}")]
    Invalid(String),
}

pub type Result<T> = std::result::Result<T, Error>;
