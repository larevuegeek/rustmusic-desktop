#[derive(Debug, Clone, PartialEq)]
pub enum ArtistsMsg {
    Sort(String),
    NoPortrait,
    ClearFilters,
    /// « artists » ou « composers ».
    Mode(&'static str),
    Letter(String),
    /// Géométrie de la zone défilante des artistes.
    Scrolled(crate::models::shared::CarouselGeometry),
    SearchSettled(u64),
}
