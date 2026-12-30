//! La liste des playlists : chargement des données et réponse aux messages.

use crate::models::playlists::*;
use crate::app::music_app::MusicApp;
use crate::commands::playlist::playlist_command;
use crate::models::layout::ToastKind;
use karbon_ui::intl::t;

impl MusicApp {

    /// La playlist écrite en .m3u8 ; les morceaux d'un serveur sont laissés de côté.
    pub(crate) fn m3u_export(&mut self, id: i64, dest: String) {
        let name = self.data.playlists.iter().find(|p| p.id == id).map(|p| p.name.clone()).unwrap_or_default();
        let app = self.backend.app.clone();
        self.backend.call(async move { playlist_command::playlist_export_m3u(app.state(), id, dest).await }, move |me, r| {
            match r {
                Ok((written, skipped)) => {
                    let mut message = t("playlist.export_m3u_done").replace("{n}", &written.to_string());
                    if skipped > 0 {
                        message += &format!(" · {}", t("playlist.export_m3u_skipped").replace("{n}", &skipped.to_string()));
                    }
                    me.toast(ToastKind::Success, name, Some(message));
                }
                Err(e) => me.toast_error(t("playlist.export_m3u"), e),
            }
            true
        });
    }

    pub(crate) fn playlists_search(&mut self, value: String) -> bool {
        self.views.playlists.search = value;
        true
    }

    pub(crate) fn playlists_update(&mut self, msg: PlaylistsMsg) -> bool {
        let page = &mut self.views.playlists;
        match msg {
            PlaylistsMsg::Kind(k) => page.kind = k,
            PlaylistsMsg::Sort(k) => {
                page.sort = k;
                self.menu = None;
            }
            PlaylistsMsg::ClearFilters => {
                page.search.clear();
                page.kind = "toutes";
            }
            PlaylistsMsg::Pin(id, pinned) => {
                if let Some(p) = self.data.playlists.iter_mut().find(|p| p.id == id) {
                    p.pinned = pinned;
                }
                let app = self.backend.app.clone();
                self.backend.fire(async move {
                    let _ = playlist_command::set_playlist_pinned(app.state(), id, pinned).await;
                });
            }
            PlaylistsMsg::Delete(id, name) => self.playlist_delete(id, name),
            PlaylistsMsg::Play(id) => {
                self.play_collection(crate::models::library::CollectionSource::Playlist(id));
                return false;
            }
        }
        true
    }
}
