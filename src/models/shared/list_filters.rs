use crate::models::quality::QualityTier;

/// Le panneau Filtres d'une liste (albums, morceaux, artistes) : plusieurs choix par
/// rubrique, des bascules, et l'état de sa liste des genres.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ListFilters {
    pub genres: Vec<String>,
    /// Premières années des décennies (1990).
    pub decades: Vec<i32>,
    /// Années choisies une à une ; avec les décennies, une seule rubrique (ou).
    pub years: Vec<i32>,
    /// Types d'album (`album_type` : « album », « single », « ep », « compilation »).
    pub types: Vec<String>,
    pub tiers: Vec<QualityTier>,
    /// Formats en capitales (« FLAC »).
    pub formats: Vec<String>,
    pub without_cover: bool,
    pub without_genre: bool,
    /// Morceaux : titres aimés seulement (filtré par la base).
    pub favorites: bool,
    /// Artistes : sans portrait.
    pub without_portrait: bool,
    /// Recherche dans la liste des genres, et liste dépliée.
    pub genre_query: String,
    pub genre_open: bool,
    /// Liste des années dépliée.
    pub year_open: bool,
}
