//! Bouton « Ajouter à une playlist » du lecteur : le menu du morceau affiché (en cours ou
//! dernier écouté), ouvert sur le bouton et affiché par `player/PlayerAddMenu.ui`.

use crate::app::music_app::MusicApp;
use crate::models::tracks::{TrackMenuAt, TrackMenuMsg};
use karbon_ui::ui::runtime::Key;

/// Identifiant du bouton, ancre du menu.
pub(crate) const PLAYER_ADD_ID: &str = "player.add";

impl MusicApp {
    /// Le menu du morceau est ouvert depuis ce bouton.
    pub(crate) fn player_add_open(&self) -> bool {
        self.views.track_menu.as_ref().is_some_and(|m| matches!(&m.at, TrackMenuAt::Named(n) if n == PLAYER_ADD_ID))
    }

    /// `path` vide : le morceau affiché par le lecteur (en cours, sinon dernier écouté).
    pub(crate) fn player_add_to_playlist(&mut self, path: String) -> bool {
        let path = match path.is_empty() {
            false => path,
            true => match self.data.player.path.clone().or_else(|| self.data.recent.first().map(|r| r.path.clone())) {
                Some(p) => p,
                None => return false,
            },
        };
        let app = self.backend.app.clone();
        self.backend.call(
            async move { crate::commands::playlist::playlist_view_command::get_tracks_view_by_paths(app.state(), vec![path]).await.unwrap_or_default() },
            |me, rows| {
                let Some(track) = rows.into_iter().next() else { return false };
                me.track_menu_open(TrackMenuAt::Named(PLAYER_ADD_ID.into()), track, false)
            },
        );
        false
    }

    /// Texte cherché : la première playlist trouvée est celle qu'Entrée choisit.
    pub(crate) fn player_add_search(&mut self, text: String) -> bool {
        let Some(m) = self.views.track_menu.as_mut() else { return false };
        m.playlist_cursor = (!text.trim().is_empty()).then_some(0);
        m.playlist_query = text;
        true
    }

    /// Flèches et Entrée du champ de recherche.
    pub(crate) fn player_add_key(&mut self, key: Key) -> bool {
        let ids = self.player_add_menu().ids();
        let Some(m) = self.views.track_menu.as_mut() else { return false };
        let Some(last) = ids.len().checked_sub(1) else { return false };
        m.playlist_cursor = match key {
            Key::Down => Some(m.playlist_cursor.map_or(0, |i| (i + 1).min(last))),
            Key::Up => m.playlist_cursor.map(|i| i.saturating_sub(1)),
            Key::Enter => {
                let Some(id) = m.playlist_cursor.and_then(|i| ids.get(i)) else { return false };
                return self.track_menu_update(TrackMenuMsg::AddTo(*id));
            }
            _ => return false,
        };
        true
    }
}

#[cfg(test)]
mod tests;
