//! Les filtres Genre, Année, Qualité : un choix s'applique à la page ouverte.

use crate::app::music_app::MusicApp;
use crate::models::app::{Menu, Route};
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
