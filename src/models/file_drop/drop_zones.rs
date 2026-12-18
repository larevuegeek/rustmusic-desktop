use crate::models::file_drop::DropRow;
use crate::models::tracks::Tier;

/// Les deux moitiés : lire, ou ajouter.
#[derive(Debug, Clone, PartialEq)]
pub struct DropZones {
    pub title: String,
    pub subtitle: String,
    pub quality: Option<(Tier, String)>,
    /// Pochettes dessinées à gauche ; la première donne l'ambiance.
    pub covers: Vec<String>,
    pub playlists: bool,
    pub left: bool,
    pub play: String,
    pub play_sub: String,
    pub add: String,
    pub add_sub: String,
    pub rows: Vec<DropRow>,
    /// Ce qui est déposé, à la fin de la liste.
    pub slot: DropRow,
}
