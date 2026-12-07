use crate::models::quality::QualityTier;

/// Un niveau de qualité, et éventuellement l'un de ses groupes (« 24/96 », « FLAC », « MP3 320 »).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct QualityPick {
    pub tier: QualityTier,
    pub group: Option<String>,
}
