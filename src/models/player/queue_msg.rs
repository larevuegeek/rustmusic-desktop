use karbon_ui::ui::drag_drop::DropEvent;

use crate::models::tracks::TrackMenuAt;

/// Où déplacer un titre à venir depuis son menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QueueShift {
    /// Juste après le titre en cours.
    Next,
    Up,
    Down,
}

/// Réordonner les titres à venir (volet de la file et mini-lecteur).
#[derive(Debug, Clone, PartialEq)]
pub enum QueueMsg {
    /// Appui sur une ligne (`queue_id`), qui peut devenir un glisser.
    Grab(String),
    Drop(DropEvent),
    /// Menu d'une ligne : ouvrir (`queue_id`), fermer, déplacer, retirer.
    Menu(TrackMenuAt, String),
    CloseMenu,
    Shift(QueueShift),
    Remove,
}

/// Menu ouvert sur un titre à venir.
#[derive(Debug, Clone, PartialEq)]
pub struct QueueMenu {
    pub at: TrackMenuAt,
    pub queue_id: String,
}

/// Le menu tel qu'il s'affiche : un titre au bout ne va pas plus loin.
pub struct QueueMenuView {
    pub at: TrackMenuAt,
    pub title: String,
    pub can_rise: bool,
    pub can_sink: bool,
}
