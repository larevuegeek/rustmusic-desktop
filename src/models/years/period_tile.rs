use karbon_ui::ui::prelude::*;
use crate::models::app::Msg;

/// Une carte de la grille des années : une décennie ou une année.
pub struct PeriodTile {
    pub decade: i64,
    pub year: Option<i64>,
    /// « Décennie » ou « Année ».
    pub kicker: String,
    pub label: String,
    pub covers: [Option<String>; 4],
    /// Cases sans pochette : un dégradé dans la teinte de la décennie.
    pub tiles: [Vec<Background>; 4],
    pub color: Color,
    pub fade: Vec<Background>,
    pub albums_n: String,
    pub albums_label: String,
    pub tracks_n: String,
    pub tracks_label: String,
    pub artists: String,
    /// Libellé du bouton de lecture (« Mix des années 90 »).
    pub mix: String,
    /// La fiche, ou la case à cocher en mode sélection.
    pub open: Msg,
    pub checked: Option<bool>,
}
