//! Une vue que karbon-ui refuse (page trop longue…) : RustMusic quitte la page au lieu de
//! se fermer, la musique continue.

use crate::app::music_app::MusicApp;
use crate::models::app::{Msg, Route};

#[cfg(test)]
mod tests;

impl MusicApp {
    /// Replie les albums d'un artiste, sinon revient à la page d'avant, sinon à l'accueil.
    /// `false` : déjà à l'accueil, la dernière vue reste telle quelle.
    pub(crate) fn leave_refused_page(&mut self, error: &karbon_ui::Error) -> bool {
        log::error!("🖥  Vue refusée ({:?}) : {error}", self.route());
        let many_open = self.views.artist.as_ref().is_some_and(|p| p.open_items.len() > 1);
        if matches!(self.route(), Route::Artist(_)) && many_open {
            self.artist_open_first();
        } else {
            self.views.selection = None;
            let before = self.history.current().clone();
            if !self.history.back() && before != Route::Home {
                self.history.replace(Route::Home);
            }
            if !self.follow_route(&before) {
                return false;
            }
        }
        self.handle(Msg::CloseMenu);
        self.toast_refused(error.to_string());
        true
    }
}
