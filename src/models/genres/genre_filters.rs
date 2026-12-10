use crate::models::quality::QualityTier;

/// Crans du curseur « Masquer les petits genres » : titres au moins.
pub const GENRE_MIN_STEPS: [i64; 9] = [1, 5, 10, 25, 50, 100, 250, 500, 1000];

/// Le panneau Filtres : un minimum de titres, et plusieurs décennies, niveaux et formats.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct GenreFilters {
    /// Cran de `GENRE_MIN_STEPS` (0 : aucun genre masqué).
    pub min_step: usize,
    /// Premières années des décennies (1990).
    pub decades: Vec<i32>,
    pub tiers: Vec<QualityTier>,
    /// Formats en capitales (« FLAC », « DSF »).
    pub formats: Vec<String>,
}
