//! Bouton « Ajouter à une playlist » du lecteur : le menu du morceau affiché (en cours ou
//! dernier écouté), réduit à ses playlists, ouvert sur le bouton.

use crate::app::music_app::MusicApp;
use crate::models::tracks::TrackMenuAt;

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
                me.track_menu_open(TrackMenuAt::Named(PLAYER_ADD_ID.into()), track, false);
                if let Some(m) = me.views.track_menu.as_mut() {
                    m.sub = true;
                    m.playlists_only = true;
                }
                true
            },
        );
        false
    }
}
