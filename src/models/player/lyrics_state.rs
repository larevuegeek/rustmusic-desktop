use crate::models::player::*;

#[derive(Default)]
pub struct LyricsState {
    /// Le morceau dont les paroles sont chargées.
    pub path: Option<String>,
    pub status: LyricsStatus,
    pub error: Option<String>,
    pub plain: Option<String>,
    /// Lignes synchronisées, triées par instant.
    pub lines: Vec<LyricLine>,
    /// Lignes mot à mot (Lyricsfile), vide sans instants par mot.
    pub words: Vec<LyricLine>,
    pub source: String,
    /// Les mots viennent d'un `.lyricsfile.yaml` posé à côté du morceau.
    pub words_file: bool,
    /// Les lignes sont tirées du document mot à mot, faute de lignes synchronisées.
    pub lines_from_words: bool,
    /// Les mots viennent de LRCLIB, les lignes du fichier (#70).
    pub words_online: bool,
    /// Seulement du texte brut, masqué par le réglage `lyrics_synced_only`.
    pub plain_hidden: bool,
    pub refreshing: bool,
    /// Paroles LRCLIB d'un fichier local : elles peuvent être écrites à côté.
    pub savable: bool,
    pub saving: bool,
    /// Instant (ms) de la ligne cliquée, jusqu'au déplacement suivant.
    pub clicked: Option<f64>,
}
