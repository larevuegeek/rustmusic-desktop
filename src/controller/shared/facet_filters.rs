//! Les filtres Genre, Année, Qualité : un choix s'applique à la page ouverte.

use crate::app::music_app::MusicApp;
use crate::models::app::{Menu, Route, Section};
use crate::models::shared::*;

impl Facets {
    fn apply(&mut self, msg: FacetMsg) {
        match msg {
            FacetMsg::Genre(g) => self.genre = g,
            FacetMsg::Years(y) => self.years = y,
            FacetMsg::Quality(q) => self.quality = q,
            FacetMsg::Menu(_) => {}
        }
    }
}

impl MusicApp {
    pub(crate) fn facet_update(&mut self, msg: FacetMsg) -> bool {
        if let FacetMsg::Menu(facet) = msg {
            let anchor = facet.anchor();
            self.menu = if self.popup(anchor) { None } else { Some(Menu::Popup(anchor)) };
            return true;
        }
        self.menu = None;
        match self.route().clone() {
            Route::Library(Section::Albums) => {
                let Some(page) = self.views.albums.as_mut() else { return false };
                page.facets.apply(msg);
                page.window.reset();
            }
            Route::Library(Section::Tracks) => {
                // La base filtre par albums : ceux du niveau choisi, en liste JSON.
                let albums = match &msg {
                    FacetMsg::Quality(Some(q)) => Some(serde_json::to_string(&self.data.albums.iter().filter(|a| q.matches(a)).map(|a| a.id.as_str()).collect::<Vec<_>>()).unwrap_or_default()),
                    _ => None,
                };
                let Some(page) = self.views.tracks.as_mut() else { return false };
                if matches!(msg, FacetMsg::Quality(_)) {
                    page.quality_albums = albums;
                }
                page.facets.apply(msg);
                self.tracks_reload();
            }
            Route::Genre(_) | Route::Decade(_) | Route::Composer(_) | Route::Mix(_) | Route::Quality(_) => {
                let Some(page) = self.views.genre.as_mut() else { return false };
                page.facets.apply(msg);
                page.window.reset();
            }
            _ => return false,
        }
        true
    }
}
