/// Niveaux et formats gardés dans l'onglet Morceaux (vide : tous).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TrackSound {
    /// Rangs SQL (`TRACK_QUALITY_RANK`).
    pub ranks: Vec<i64>,
    pub formats: Vec<String>,
}
