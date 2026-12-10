use crate::models::sidebar::*;
use crate::entity::library::library_pin::LibraryPinView;
use crate::entity::library::library_track::TrackLocation;
use crate::query::artist::track_artist_row::TrackArtistRow;

/// État de la barre que `Data` ne garde pas.
#[derive(Default)]
pub struct SidebarState {
    /// La bibliothèque et ses épingles.
    pub pins_library: Option<i64>,
    pub pins: Vec<LibraryPinView>,
    /// `locateOne($player.pathFile)` : le chemin localisé et son lieu.
    pub place: Option<(String, Option<TrackLocation>)>,
    /// Les artistes crédités du morceau localisé, dans l'ordre du tag.
    pub place_artists: Vec<TrackArtistRow>,
    /// Mode « Organiser ».
    pub organize: bool,
    /// Mode édition des tuiles de navigation (ordre, affichage).
    pub edit_tiles: bool,
    /// Le menu d'un épinglé ouvert.
    pub item_menu: Option<ItemMenu>,
}
