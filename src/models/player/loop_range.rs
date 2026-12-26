use std::path::PathBuf;

/// Boucle A-B demandée au lecteur : arrivé à `end`, le titre `path` reprend à `start`.
/// En secondes depuis le début du titre ; le moteur arrondit à l'image la plus proche.
#[derive(Debug, Clone, PartialEq)]
pub struct LoopRange {
    pub path: PathBuf,
    pub start: f64,
    /// `None` : la fin du titre.
    pub end: Option<f64>,
}

impl LoopRange {
    /// Boucle la plus courte acceptée, en secondes.
    pub const MIN_SECS: f64 = 1.0;
}
