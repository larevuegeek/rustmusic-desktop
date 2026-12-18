use crate::models::tracks::TrackMenuAt;

/// Menu du clic droit sur un onglet de la bibliothèque.
#[derive(Debug, Clone, PartialEq)]
pub struct TabMenu {
    /// `None` : l'accueil, qui ne bouge pas.
    pub key: Option<&'static str>,
    pub at: TrackMenuAt,
}
