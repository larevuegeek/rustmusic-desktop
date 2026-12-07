use crate::models::quality::*;

/// Un niveau en liste : en-tête, groupes en pastilles, et ses cartes en grille.
pub struct TierView {
    pub tier: QualityTier,
    pub short: &'static str,
    pub hue: f32,
    pub name: String,
    pub rule: String,
    pub albums_n: (String, String),
    pub tracks_n: (String, String),
    /// (groupe, nombre d'albums lisible).
    pub chips: Vec<(String, String)>,
    pub mix: String,
    pub tiles: Vec<QualityTile>,
}
