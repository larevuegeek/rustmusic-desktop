use crate::models::tracks::*;

/// La table prête à dessiner.
#[derive(Debug, Clone, Default)]
pub struct Table {
    pub head: Vec<HeadCell>,
    pub rows: Vec<Row>,
    pub detailed: bool,
    /// Lignes basses (densité compacte).
    pub compact: bool,
    /// Aucune colonne n'absorbe la place : un remplissage après les colonnes.
    pub filler: bool,
    /// Ligne amenée en haut quand la zone défilante apparaît (`scroll-initial-target`).
    pub target: Option<usize>,
    /// Table fenêtrée : morceaux en tout, rang du premier bâti, section de la page.
    pub window: Option<(usize, usize, usize)>,
}
