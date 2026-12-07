use crate::models::tracks::*;
use crate::query::track::track_list_row::TrackListRow;

/// Le morceau du menu ouvert.
pub struct TrackMenu {
    pub at: TrackMenuAt,
    pub track: TrackListRow,
    pub sub: bool,
    pub nav: bool,
    /// Ouvert depuis une playlist ou l'historique : l'intitulé de « Retirer ».
    pub remove: Option<String>,
    /// Format réinscriptible : « Modifier les tags » proposé (vérifié à l'ouverture).
    pub writable: bool,
    /// Ouvert par le bouton « Ajouter à une playlist » du lecteur : les playlists seules.
    pub playlists_only: bool,
}
