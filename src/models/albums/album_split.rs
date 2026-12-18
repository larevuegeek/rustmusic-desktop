use std::collections::BTreeSet;

use crate::core::album_split::proposal::SplitProposal;
use crate::query::track::track_list_row::TrackListRow;

/// La fenêtre « Séparer l'album ».
pub struct AlbumSplit {
    pub album_id: String,
    pub title: String,
    /// Dans l'ordre du disque ; les groupes et la sélection y pointent.
    pub tracks: Vec<TrackListRow>,
    pub proposal: SplitProposal,
    pub manual: bool,
    /// « Séparer par artiste » demandé alors que la proposition n'est pas sûre.
    pub by_artist: bool,
    /// Des titres ont été déplacés.
    pub edited: bool,
    pub groups: Vec<Vec<usize>>,
    pub selected: BTreeSet<usize>,
    pub applying: bool,
}
