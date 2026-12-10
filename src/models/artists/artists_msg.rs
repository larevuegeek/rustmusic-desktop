#[derive(Debug, Clone, PartialEq)]
pub enum ArtistsMsg {
    Sort(String),
    Filter(crate::models::shared::FilterMsg),
    ClearFilters,
    /// « artists » ou « composers ».
    Mode(&'static str),
    Letter(String),
    /// Éléments à bâtir, demandés par la grille fenêtrée (`onrange`).
    Range(std::ops::Range<usize>),
    SearchSettled(u64),
}
