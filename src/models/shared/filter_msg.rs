use crate::models::quality::QualityTier;

/// Un geste dans un panneau Filtres.
#[derive(Debug, Clone, PartialEq)]
pub enum FilterMsg {
    Genre(String),
    Decade(i32),
    Type(String),
    Tier(QualityTier),
    Format(String),
    NoCover,
    Untagged,
    Favorites,
    NoPortrait,
    /// Déplie ou replie la liste des genres.
    GenreList,
    /// « Tout effacer » du panneau.
    Reset,
}
