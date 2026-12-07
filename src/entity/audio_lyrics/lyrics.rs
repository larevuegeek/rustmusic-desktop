use serde::{Deserialize, Serialize};
use sqlx::FromRow;

/// D'où viennent les paroles. Stocké en TEXT, sérialisé en lowercase.
/// `None` = on a cherché et rien trouvé (évite de re-spammer LRCLIB).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type)]
#[serde(rename_all = "lowercase")]
#[sqlx(rename_all = "lowercase")]
pub enum LyricsSource {
    /// Tags du fichier (USLT, LYRICS, ©lyr…).
    Embedded,
    Sidecar,
    Lrclib,
    Manual,
    Server,
    None,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct Lyrics {
    pub track_id: String,
    pub plain: Option<String>,
    pub synced: Option<String>,
    pub source: LyricsSource,
    pub fetched_at: i64,
    pub lrclib_id: Option<i64>,
    /// Document Lyricsfile mot à mot ; vide s'il n'y en a pas, `None` s'il n'a pas été demandé.
    pub lyricsfile: Option<String>,
}

impl Lyrics {
    /// Le Lyricsfile mot à mot, s'il y en a un.
    pub fn words(&self) -> Option<&str> {
        self.lyricsfile.as_deref().filter(|l| !l.trim().is_empty())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LyricsUpsert {
    pub track_id: String,
    pub plain: Option<String>,
    pub synced: Option<String>,
    pub source: LyricsSource,
    pub lrclib_id: Option<i64>,
    pub lyricsfile: Option<String>,
}
