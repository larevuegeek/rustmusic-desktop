#[derive(Debug, Clone, PartialEq)]
pub enum GenreMsg {
    /// `albums`, `tracks` ou `artists`.
    View(&'static str),
    SortAlbums(&'static str),
    Sort(String),
    /// Cartes d'album suivantes ou précédentes (fenêtre de `CARDS`).
    /// Géométrie de la zone défilante de la fiche.
    Scrolled(crate::models::shared::CarouselGeometry),
    /// Période : une année de la décennie, ou toute la décennie.
    Year(Option<i64>),
    PlayAll,
    Shuffle,
}
