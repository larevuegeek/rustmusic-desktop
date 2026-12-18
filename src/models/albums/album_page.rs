use crate::query::album::album_detail_row::AlbumDetailRow;
use crate::query::track::track_list_row::TrackListRow;

pub struct AlbumPage {
    pub id: String,
    pub album: Option<AlbumDetailRow>,
    /// Tous les fichiers ; `tracks` n'a chaque titre qu'une fois.
    pub files: Vec<TrackListRow>,
    pub tracks: Vec<TrackListRow>,
    pub loading_state: bool,
    pub error: bool,
    pub sort: Option<String>,
    pub asc: bool,
    pub others_by_year: bool,
    pub similar: Vec<String>,
    /// Bandeau « semble en contenir deux ».
    pub split: Option<crate::models::albums::SplitHint>,
    pub similar_artists: Vec<String>,
    /// Lignes bâties autour de la vue.
    pub windows: crate::models::shared::SectionWindows,
}
