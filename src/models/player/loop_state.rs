use crate::models::player::{LoopPoints, LoopRange};

/// Boucle A-B du titre chargé.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LoopState {
    /// Titre auquel tout ce qui suit se rapporte.
    pub path: Option<String>,
    /// Points gardés dans la base ; prioritaires sur ceux des tags.
    pub saved: LoopPoints,
    pub tags: LoopPoints,
    /// Base et tags du fichier déjà demandés.
    pub asked: bool,
    pub tags_asked: bool,
    /// Dernière boucle donnée au moteur.
    pub sent: Option<LoopRange>,
    /// Secondes jouées aux tours précédents : l'écoute compte même sur une boucle courte.
    pub played: f64,
}
