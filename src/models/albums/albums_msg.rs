use crate::models::albums::*;
use crate::models::shared::FilterMsg;

#[derive(Debug, Clone, PartialEq)]
pub enum AlbumsMsg {
    Sort(String),
    Filter(FilterMsg),
    ClearFilters,
    View(ViewMode),
    Letter(String),
    /// Éléments à bâtir, demandés par la grille fenêtrée (`onrange`).
    Range(std::ops::Range<usize>),
    SearchSettled(u64),
    /// Lecture de l'album (bouton de la carte).
    Play(String),
    /// Ajout à la file (ligne de la liste).
    Enqueue(String),
}
