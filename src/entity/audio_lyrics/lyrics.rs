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
    /// Mot à mot de LRCLIB pour des paroles du fichier qui n'en ont pas (#70) ; vide : rien trouvé.
    #[sqlx(default)]
    #[serde(skip_serializing, default)]
    pub online_words: Option<String>,
    /// Quand LRCLIB a été consulté pour ces mots ; `None` : pas encore.
    #[sqlx(default)]
    #[serde(skip_serializing, default)]
    pub online_words_checked_at: Option<i64>,
    /// Les mots viennent de LRCLIB, les lignes du fichier.
    #[sqlx(skip)]
    #[serde(default)]
    pub words_online: bool,
    /// LRCLIB pas encore consulté pour le mot à mot de ces paroles du fichier.
    #[sqlx(skip)]
    #[serde(default)]
    pub words_lookup: bool,
}

impl Lyrics {
    /// Le Lyricsfile mot à mot, s'il y en a un.
    pub fn words(&self) -> Option<&str> {
        self.lyricsfile.as_deref().filter(|l| !l.trim().is_empty())
    }

    /// Le Lyricsfile à afficher en mots : celui du fichier, ou celui de LRCLIB posé sur ses lignes.
    pub fn shown_words(&self) -> Option<&str> {
        match self.words_online {
            true => self.online_words.as_deref(),
            false => self.words(),
        }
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
