#[derive(Debug, Clone, PartialEq)]
pub enum PlaylistMsg {
    Sort(String),
    PlayAll,
    Shuffle,
    Pin,
    AskDelete(bool),
    Delete,
    ClearHistory,
    /// Nouveau tirage d'une playlist intelligente au hasard.
    Redraw,
    /// Retire le morceau (rang dans l'ordre affiché) de la playlist, des likes.
    Remove(usize),
    /// Un geste du panneau Filtres.
    Filter(crate::models::shared::FilterMsg),
}
