use crate::models::quality::QualityTier;

/// Le son d'un fichier : deux fichiers du même son ne sont pas deux qualités.
#[derive(Debug, Clone, PartialEq)]
pub struct Sound {
    pub tier: QualityTier,
    /// En capitales.
    pub format: String,
    /// Zéro avec perte.
    pub bits: i64,
    pub rate: i64,
    pub kbps: i64,
}
