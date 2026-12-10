//! Les infos cliquables de la barre du lecteur : la fiche du morceau, de ses artistes, de
//! son album, de son année et de ses genres.

use crate::app::music_app::MusicApp;
use crate::models::app::{Msg, Route};
use crate::models::player::PlayingLink;
use crate::models::years::YearsMsg;
use crate::entity::library::library_track::TrackLocation;

impl MusicApp {
    /// Le message qui ouvre la fiche, ou `None` : morceau hors de la bibliothèque ouverte
    /// (fichier ouvert à la volée, autre bibliothèque), lieu pas encore connu, sans année.
    pub fn playing_link(&self, link: PlayingLink, year: &str) -> Option<Msg> {
        let route = match link {
            PlayingLink::Year => {
                let year: i64 = year.trim().parse().ok().filter(|y| *y > 0)?;
                return Some(Msg::Years(YearsMsg::Open(year - year % 10, Some(year))));
            }
            PlayingLink::Track => Route::Track(self.playing_place()?.library_track_id.clone()),
            PlayingLink::Artist => Route::Artist(self.playing_place()?.artist_id.clone()?),
            PlayingLink::Album => Route::Album(self.playing_place()?.library_album_id.clone()?),
        };
        Some(Msg::Go(route))
    }

    /// Les artistes de la barre, chacun avec sa page (sans lien hors de la bibliothèque) :
    /// ceux du morceau, ou l'artiste de l'album (`player_artists`). Vide : le texte du tag.
    pub fn playing_artists(&self) -> Vec<(String, Option<Msg>)> {
        let Some(place) = self.playing_place() else { return Vec::new() };
        let go = |id: &str| Some(Msg::Go(Route::Artist(id.to_string())));
        if self.data.setting("player_artists") == Some("album") {
            return match (&place.album_artist_id, &place.album_artist_name) {
                (Some(id), Some(name)) => vec![(name.clone(), go(id))],
                _ => Vec::new(),
            };
        }
        self.views
            .sidebar
            .place_artists
            .iter()
            .map(|a| (a.name.clone(), a.library_artist_id.as_ref().and_then(|_| go(&a.artist_id))))
            .collect()
    }

    /// La page d'un genre du morceau, dans la bibliothèque ouverte.
    pub fn playing_genre_link(&self, genre: &str) -> Option<Msg> {
        self.data.library_id?;
        Some(Msg::Go(Route::Genre(genre.to_string())))
    }

    /// Le lieu du morceau en cours, s'il est dans la bibliothèque ouverte.
    fn playing_place(&self) -> Option<&TrackLocation> {
        let (path, place) = self.views.sidebar.place.as_ref()?;
        place
            .as_ref()
            .filter(|p| self.data.player.path.as_deref() == Some(path.as_str()) && self.data.library_id == Some(p.library_id))
    }
}
