use crate::models::player::LoopEdge;

/// Menu de la boucle A-B.
#[derive(Debug, Clone, PartialEq)]
pub enum LoopMsg {
    /// Pose le point à la position de lecture.
    Here(LoopEdge),
    /// Déplace le point, en secondes.
    Nudge(LoopEdge, f64),
    /// Écouter le raccord : quelques secondes avant B.
    Seam,
    /// Oublie les points réglés à la main.
    Clear,
}
