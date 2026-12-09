use crate::core::audio_lyrics::print_page::PrintLine;
use crate::models::player::*;

/// Fenêtre d'impression des paroles : le morceau et la mise en page choisie.
#[derive(Debug, Clone, Default)]
pub struct LyricsPrintState {
    pub title: String,
    pub artist: Option<String>,
    /// Album et année, assemblés.
    pub album: Option<String>,
    /// Pochette : chemin ou adresse `data:`.
    pub cover: Option<String>,
    pub lines: Vec<PrintLine>,
    pub has_translation: bool,
    pub layout: PrintLayout,
    /// Page en cours d'écriture.
    pub busy: bool,
}
