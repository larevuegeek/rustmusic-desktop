use crate::models::quality::QualityPick;
use karbon_ui::ui::prelude::*;

/// Une carte de la grille des qualités : un niveau ou l'un de ses groupes.
pub struct QualityTile {
    pub pick: QualityPick,
    /// « Niveau », « Résolution », « Format »…
    pub kicker: String,
    pub label: String,
    pub covers: [Option<String>; 4],
    pub tiles: [Vec<Background>; 4],
    pub color: Color,
    pub fade: Vec<Background>,
    pub albums_n: String,
    pub albums_label: String,
    pub tracks_n: String,
    pub tracks_label: String,
    /// Albums mixtes pour un niveau, sinon les artistes les plus présents.
    pub sub: String,
    pub mix: String,
}
