use std::collections::VecDeque;
use std::ops::Range;
use std::path::PathBuf;
use std::sync::Arc;

use crate::models::file_drop::DropKeep;
use crate::service::library::cue_sheets::CueSheets;

/// Morceaux déposés qui rejoignent la file lot par lot.
pub struct DropFeed {
    pub files: Arc<Vec<PathBuf>>,
    pub sheets: Arc<CueSheets>,
    pub batches: VecDeque<Range<usize>>,
    /// Faux : à la suite de la file.
    pub play: bool,
    /// Ce qui manque à la bibliothèque, s'il y en a une où l'ajouter.
    pub keep: Option<DropKeep>,
    /// Dernier titre ajouté ; la file vidée ou remplacée entre-temps ne l'a plus.
    pub last: Option<String>,
}
