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
    /// Menu du lecteur : le texte cherché parmi les playlists, et la ligne qu'Entrée choisit.
    pub playlist_query: String,
    pub playlist_cursor: Option<usize>,
}
