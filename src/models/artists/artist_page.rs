use std::collections::HashSet;
use crate::query::album::album_list_row::AlbumListRow;
use crate::query::artist::artist_detail_row::ArtistDetailRow;
use crate::query::artist::artist_list_row::ArtistListRow;
use crate::query::track::track_list_row::TrackListRow;

pub struct ArtistPage {
    pub id: String,
    pub artist: Option<ArtistDetailRow>,
    pub portrait: Option<String>,
    /// Tous les fichiers ; `tracks` n'a chaque titre qu'une fois.
    pub files: Vec<TrackListRow>,
    pub tracks: Vec<TrackListRow>,
    pub albums: Vec<AlbumListRow>,
    pub similar: Vec<ArtistListRow>,
    /// Aussi compositeur : son nom et son nombre d'albums.
    pub composer: Option<(String, usize)>,
    pub loading_tracks: bool,
    pub loading_albums: bool,
    pub error: bool,
    pub sort: String,
    pub asc: bool,
    pub open_items: HashSet<String>,
    /// Lignes bâties autour de la vue.
    pub windows: crate::models::shared::SectionWindows,
}
