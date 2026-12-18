//! Les playlists trouvées pendant l'analyse : message, fenêtre, import (#116).

use std::collections::BTreeSet;

use karbon_ui::intl::{t, t_count, t_with};

use crate::app::music_app::MusicApp;
use crate::app::platform::app_state::AppState;
use crate::controller::playlists::playlist_import::ACTION_MS;
use crate::models::app::Msg;
use crate::models::layout::{Toast, ToastKind};
use crate::models::playlists::{FoundPlaylists, FoundPlaylistsMsg};
use crate::service::playlist::found_playlists;

impl MusicApp {
    /// « 5 playlists trouvées », à la fin d'une analyse.
    pub(crate) fn playlists_found(&mut self, payload: &serde_json::Value) {
        let (Some(library), Some(count)) = (payload["library_id"].as_i64(), payload["count"].as_i64()) else { return };
        // Un autre profil a lancé l'analyse : ses playlists ne regardent pas celui-ci.
        if !self.data.libraries.iter().any(|l| l.id == library) {
            return;
        }
        let message = payload["folder"].as_str().map_or_else(|| t("found_playlists.toast_text_n"), |f| t_with("found_playlists.toast_text", &[("folder", f)]));
        let toast = Toast {
            id: 0,
            kind: ToastKind::Success,
            title: t_count(count, "found_playlists.title_one", "found_playlists.title_n"),
            message: Some(message),
            detail: None,
            action: Some((t("found_playlists.choose"), Msg::FoundPlaylists(FoundPlaylistsMsg::Open(library)))),
            cover: None,
        };
        self.toast_push(toast, ACTION_MS);
    }

    pub(crate) fn found_playlists_update(&mut self, msg: FoundPlaylistsMsg) -> bool {
        match msg {
            FoundPlaylistsMsg::Open(library) => self.found_playlists_open(library),
            FoundPlaylistsMsg::Close => return self.views.found_playlists.take().is_some(),
            FoundPlaylistsMsg::Toggle(id) => {
                let Some(window) = self.views.found_playlists.as_mut().filter(|w| !w.importing) else { return false };
                if !window.lists().iter().any(|l| l.id == id && l.found > 0) {
                    return false;
                }
                if !window.checked.remove(&id) {
                    window.checked.insert(id);
                }
            }
            FoundPlaylistsMsg::Import => self.found_playlists_import(),
        }
        true
    }

    fn found_playlists_open(&mut self, library: i64) {
        self.menu = None;
        self.views.library_manage = None;
        self.views.found_playlists = Some(FoundPlaylists { library, found: None, checked: BTreeSet::new(), importing: false });
        let app = self.backend.app.clone();
        self.backend.call(async move { found_playlists::load(&app.state::<AppState>().pool, library).await }, move |me, r| {
            let Some(window) = me.views.found_playlists.as_mut().filter(|w| w.library == library) else { return false };
            match r {
                Ok(found) => {
                    window.checked = found.lists.iter().filter(|l| l.found > 0 && !l.refused).map(|l| l.id).collect();
                    window.found = Some(found);
                }
                Err(e) => {
                    me.views.found_playlists = None;
                    me.toast_error(t("found_playlists.menu"), e);
                }
            }
            true
        });
    }

    fn found_playlists_import(&mut self) {
        let Some(window) = self.views.found_playlists.as_mut().filter(|w| !w.importing && !w.checked.is_empty()) else { return };
        window.importing = true;
        let library = window.library;
        let (chosen, refused): (Vec<_>, Vec<_>) = window.lists().iter().filter(|l| l.found > 0).map(|l| l.id).partition(|id| window.checked.contains(id));
        let app = self.backend.app.clone();
        self.backend.call(async move { found_playlists::import(&app.state::<AppState>().pool, library, &chosen, &refused).await }, |me, r| {
            me.views.found_playlists = None;
            me.load_library_dirs();
            match r {
                Ok(report) => me.playlists_imported(report, false),
                Err(e) => me.toast_error(t("playlists_view.import_m3u"), e),
            }
            true
        });
    }
}
