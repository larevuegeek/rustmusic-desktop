use crate::models::quality::QualityTier;
use serde::{Deserialize, Serialize};

/// Les titres d'un album au même niveau, dans le même format et la même résolution.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AlbumQuality {
    pub tier: QualityTier,
    /// En capitales ; vide quand il n'est pas connu.
    pub format: String,
    /// « 24/96 », « DSD64 », « FLAC », « MP3 320 » ; vide sans format.
    pub group: String,
    /// Place du groupe dans son niveau, les plus hauts d'abord.
    pub order: i64,
    pub tracks: i64,
}

/// Ce que contient un album, du meilleur niveau au moins bon.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct AlbumQualities(pub Vec<AlbumQuality>);
