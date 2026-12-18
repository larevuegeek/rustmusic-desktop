//! Panneau Filtres des listes : la recherche dans sa liste des genres.

use crate::app::music_app::MusicApp;
use crate::models::app::{Route, Section};

impl MusicApp {
    /// Saisie dans la liste des genres du panneau de la page ouverte.
    pub(crate) fn filter_genre_search(&mut self, value: String) -> bool {
        let filters = match self.route().clone() {
            Route::Library(Section::Albums) => self.views.albums.as_mut().map(|p| &mut p.filters),
            Route::Library(Section::Tracks) => self.views.tracks.as_mut().map(|p| &mut p.filters),
            Route::Library(Section::Artists) => self.views.artists.as_mut().map(|p| &mut p.filters),
            Route::Genre(_) | Route::Decade(_) | Route::Composer(_) | Route::Mix(_) | Route::Quality(_) => self.views.genre.as_mut().map(|p| &mut p.filters),
            Route::Playlist(_) | Route::Liked | Route::Recent => self.views.playlist.as_mut().map(|p| &mut p.filters),
            _ => None,
        };
        let Some(f) = filters else { return false };
        f.genre_query = value;
        true
    }
}
