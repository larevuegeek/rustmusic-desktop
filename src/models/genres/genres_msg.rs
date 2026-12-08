#[derive(Debug, Clone, PartialEq)]
pub enum GenresMsg {
    Sort(String),
    Main,
    Untagged,
    /// La carte « Sans genre » : la vue Albums filtrée sur les albums sans genre.
    OpenUntagged,
    ClearFilters,
    Letter(String),
    /// Géométrie de la zone défilante des genres.
    Scrolled(crate::models::shared::CarouselGeometry),
    Play(String, bool),
}
