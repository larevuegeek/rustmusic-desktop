#[derive(Debug, Clone, PartialEq)]
pub enum GenreMsg {
    /// `albums`, `tracks` ou `artists`.
    View(&'static str),
    SortAlbums(&'static str),
    Sort(String),
    /// Cartes d'album suivantes ou précédentes (fenêtre de `CARDS`).
    /// Éléments à bâtir, demandés par la grille fenêtrée (`onrange`).
    Range(std::ops::Range<usize>),
    /// Période : une année de la décennie, ou toute la décennie.
    Year(Option<i64>),
    PlayAll,
    Shuffle,
    /// Un geste du panneau Filtres.
    Filter(crate::models::shared::FilterMsg),
}
