#[derive(Debug, Clone, PartialEq)]
pub enum GenresMsg {
    Sort(String),
    Main,
    Untagged,
    /// La carte « Sans genre » : la vue Albums filtrée sur les albums sans genre.
    OpenUntagged,
    ClearFilters,
    Letter(String),
    /// Éléments à bâtir, demandés par la grille fenêtrée (`onrange`).
    Range(std::ops::Range<usize>),
    Play(String, bool),
}
