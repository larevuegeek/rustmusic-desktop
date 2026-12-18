use crate::models::tracks::TrackMenuAt;
use karbon_ui::ui::drag_drop::DropEvent;

/// Ordre et affichage des onglets de la bibliothèque (clés de `LIBRARY_TABS`).
#[derive(Debug, Clone, PartialEq)]
pub enum TabsMsg {
    /// Menu d'un onglet ; `None` pour l'accueil.
    Menu(Option<&'static str>, TrackMenuAt),
    CloseMenu,
    /// Un rang vers la gauche (`true`) ou vers la droite.
    Shift(&'static str, bool),
    Drop(DropEvent),
    /// Masque ou rajoute un onglet.
    Toggle(&'static str),
    /// Masqué depuis le menu : un avis propose d'annuler.
    Hide(&'static str),
    /// Remet une liste telle quelle (« Annuler »).
    Put(Vec<&'static str>),
    /// Remet l'ordre d'origine, sans changer les onglets affichés.
    Sort,
    /// Ouvre le réglage.
    Organize,
}
