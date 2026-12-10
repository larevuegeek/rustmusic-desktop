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
    /// Retire un filtre venu de la liste des genres (`None` : tous).
    Uncarry(Option<Carried>),
}

/// Un filtre de la liste des genres porté sur la fiche.
#[derive(Debug, Clone, PartialEq)]
pub enum Carried {
    Decade(i32),
    Tier(crate::models::quality::QualityTier),
    Format(String),
}
