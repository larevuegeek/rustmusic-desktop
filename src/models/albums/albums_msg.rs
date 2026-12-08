use crate::models::albums::*;

#[derive(Debug, Clone, PartialEq)]
pub enum AlbumsMsg {
    Sort(String),
    Compilations,
    NoCover,
    ClearFilters,
    View(ViewMode),
    Letter(String),
    /// Géométrie de la zone défilante des albums.
    Scrolled(crate::models::shared::CarouselGeometry),
    SearchSettled(u64),
    /// Lecture de l'album (bouton de la carte).
    Play(String),
    /// Ajout à la file (ligne de la liste).
    Enqueue(String),
}
