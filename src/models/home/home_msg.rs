use crate::mapper::home::Size;
use karbon_ui::ui::drag_drop::{DropEvent, PanEvent};

/// Le mode « Personnaliser » de l'accueil.
#[derive(Debug, Clone, PartialEq)]
pub enum HomeMsg {
    Customize(bool),
    /// Affiche ou masque un bloc.
    Show(&'static str, bool),
    /// Affiche ou masque le sous-titre d'un bloc.
    Subtitle(&'static str, bool),
    /// Monte (`true`) ou descend un bloc d'un rang.
    Move(&'static str, bool),
    /// Un bloc lâché sur un autre bloc ou sur une place libre.
    Drop(DropEvent),
    /// Pastilles S, M, L, XL.
    Size(&'static str, Size),
    /// Poignée du bord droit.
    ResizeWidth(&'static str, PanEvent),
    /// Poignée du bord bas ; double-clic : hauteur automatique.
    ResizeHeight(&'static str, PanEvent),
    ResetHeight(&'static str),
    /// Disposition toute faite : `balanced`, `dashboard`, `clean`.
    Preset(&'static str),
    Undo,
    Redo,
    /// Disposition par défaut.
    Reset,
}
