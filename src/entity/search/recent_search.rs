use serde::Serialize;
use sqlx::FromRow;

/// Un élément ouvert depuis la recherche, relu avec ses liens (artiste, album, année).
#[derive(Debug, Serialize, Clone, Default, PartialEq, FromRow)]
pub struct RecentSearch {
    /// `track`, `album`, `artist` ou `composer`.
    pub kind: String,
    /// L'identifiant de l'élément ; le nom pour un compositeur.
    pub item: String,
    pub title: String,
    pub cover: Option<String>,
    /// Le fichier d'un morceau.
    pub path: Option<String>,
    pub artist_id: Option<String>,
    pub artist: Option<String>,
    pub album_id: Option<String>,
    pub album: Option<String>,
    pub year: Option<String>,
}
