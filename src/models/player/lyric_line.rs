/// Une ligne de paroles synchronisées.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct LyricLine {
    /// Instant de la ligne (ms), décalage `[offset:]` appliqué.
    pub at: f64,
    pub text: String,
    /// Lignes sans horodatage qui suivent la ligne dans le fichier (traduction).
    pub translation: Vec<String>,
    /// Mots chantés un à un (Lyricsfile) ; vide pour une ligne LRC.
    pub words: Vec<LyricWord>,
}

/// Un mot (ou une syllabe) d'une ligne mot à mot, ses blancs compris.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct LyricWord {
    /// Début et fin (ms).
    pub at: f64,
    pub end: f64,
    pub text: String,
}
