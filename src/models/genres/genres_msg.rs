use crate::models::quality::QualityTier;
use karbon_ui::ui::runtime::Key;

#[derive(Debug, Clone, PartialEq)]
pub enum GenresMsg {
    Sort(String),
    /// Cran du curseur « Masquer les petits genres ».
    MinStep(usize),
    /// Coche ou décoche une décennie, un niveau, un format.
    Decade(i32),
    Tier(QualityTier),
    Format(String),
    /// Coche ou décoche un genre de la liste de recherche.
    Pick(String),
    /// Touches du champ de recherche (flèches, Entrée, Échap, effacement).
    SearchKey(Key),
    /// Vide le panneau Filtres.
    ResetPanel,
    Untagged,
    /// Ouvre un genre avec les décennies, niveaux et formats choisis.
    Open(String),
    /// La carte « Sans genre » : la vue Albums filtrée sur les albums sans genre.
    OpenUntagged,
    ClearFilters,
    Letter(String),
    /// Éléments à bâtir, demandés par la grille fenêtrée (`onrange`).
    Range(std::ops::Range<usize>),
    Play(String, bool),
}
