use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct LibraryFile {
    pub id: String,
    pub library_id: i64,
    pub library_dir_id: Option<String>,
    pub cache_id: Option<i64>,
    
    pub path: String,
    pub filename: String,
    pub extension: String,
    pub size: i64,
    
    pub file_hash: Option<String>,
    pub modified_at: Option<String>,
    
    pub status: String, // pending, indexed, error, missing
    pub is_available: bool,
    pub error_message: Option<String>,
    
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub last_verified_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct LibraryFileCreate {
    pub library_id: i64,
    pub library_dir_id: Option<String>,
    pub cache_id: Option<i64>,
    
    pub path: String,
    pub filename: String,
    pub extension: String,
    pub size: i64,
    
    pub file_hash: Option<String>,
    pub modified_at: Option<String>,
    
    pub status: String, // pending, indexed, error, missing
    pub is_available: bool,
    pub error_message: Option<String>,
    
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub last_verified_at: Option<DateTime<Utc>>,
}

/// Ce qui reconnaît un fichier indexé sous un autre nom : taille, date, titre, artiste, durée.
#[derive(Debug, Clone, FromRow)]
pub struct FileFingerprint {
    pub path: String,
    pub size: i64,
    /// Secondes depuis 1970, en texte, comme au scan.
    pub modified_at: Option<String>,
    pub title: Option<String>,
    pub artist: Option<String>,
    pub duration: Option<f64>,
    pub library_album_id: Option<String>,
}

/// Un morceau indexé à qui il manque un champ, pour relire son fichier.
#[derive(Debug, Clone, FromRow)]
pub struct IncompleteRow {
    pub path: String,
    pub library_dir_id: Option<String>,
    pub modified_at: Option<String>,
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub year: Option<String>,
    pub genre: Option<String>,
}

/// Un fichier et la note de son morceau.
#[derive(Debug, Clone, FromRow)]
pub struct RatedFile {
    pub id: String,
    pub path: String,
    pub library_dir_id: Option<String>,
    pub rating: f64,
}

/// Une ligne d'un fichier audio : le fichier entier ou une de ses pistes CUE.
#[derive(Debug, Clone, FromRow)]
pub struct AudioRow {
    pub id: String,
    pub path: String,
    pub track_id: Option<String>,
    pub album_id: Option<String>,
}
