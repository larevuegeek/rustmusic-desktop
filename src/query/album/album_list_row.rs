use chrono::{DateTime, Utc};
use crate::models::quality::{AlbumQualities, QualityTier};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, Serialize, Deserialize, sqlx::FromRow)]
pub struct AlbumListRow {
    // ===== Identité Album =====
    pub id: String,
    pub library_id: i64,
    pub title: String,
    pub title_normalized: String,
    pub album_type: String, // album, single, ep, compilation
    pub musicbrainz_id: Option<String>,
    pub artist_id: Option<String>,
    pub artist: String, // nom uniquement pour listing
    pub year: Option<i32>,
    pub genre: Option<String>,
    pub cover_url: Option<String>,  // fallback éventuel depuis cache
    pub total_tracks: i64,
    pub total_duration: f64,
    pub notes: Option<String>,
    /// L'artiste n'est qu'invité sur cet album (compilation, BO, featuring).
    #[sqlx(default)]
    pub participation: bool,
    /// Meilleure qualité de l'album (profondeur, fréquence) : badge et filtre Hi-Res.
    #[sqlx(default)]
    pub max_bits: Option<i64>,
    #[sqlx(default)]
    pub max_sample_rate: Option<i64>,
    /// Ses titres par niveau, format et résolution.
    #[sqlx(default, try_from = "String")]
    pub qualities: AlbumQualities,
    /// Mini badges d'un album réuni : niveau et nom de chaque qualité.
    #[sqlx(skip)]
    #[serde(default)]
    pub versions: Vec<(QualityTier, String)>,

    // ===== Timestamps =====
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}
