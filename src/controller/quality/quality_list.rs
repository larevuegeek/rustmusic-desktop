//! L'onglet Qualité : ouverture et réponse aux messages.

use crate::app::music_app::MusicApp;
use crate::commands::library::library_command;
use crate::models::albums::AlbumsMsg;
use crate::models::app::Msg;
use crate::models::app::Route;
use crate::models::app::Section;
use crate::models::quality::*;

impl MusicApp {
    pub(crate) fn quality_open(&mut self) {
        let Some(library) = self.data.library_id else { return };
        if !self.views.quality.as_ref().is_some_and(|p| p.library_id == library) {
            self.views.quality = Some(QualityPage { library_id: library, ..Default::default() });
        }
    }

    pub(crate) fn quality_update(&mut self, msg: QualityMsg) -> bool {
        match msg {
            QualityMsg::Jump(tier) => {
                let Some(page) = self.views.quality.as_mut() else { return false };
                page.only = tier;
                true
            }
            QualityMsg::Open(pick) => {
                self.handle(Msg::Go(Route::Library(Section::Albums)));
                // La page se charge après le message : elle doit exister pour recevoir le filtre.
                self.albums_open();
                self.albums_update(AlbumsMsg::ClearFilters);
                self.albums_update(AlbumsMsg::Quality(Some(pick)))
            }
            QualityMsg::Mix(pick) => {
                self.quality_mix(pick);
                true
            }
        }
    }

    /// Cent titres pris dans les albums d'un niveau, ou d'un de ses groupes.
    fn quality_mix(&mut self, pick: QualityPick) {
        let Some(library) = self.data.library_id else { return };
        let ids: Vec<&str> = self.data.albums.iter().filter(|a| pick.matches(a)).map(|a| a.id.as_str()).collect();
        if ids.is_empty() {
            return;
        }
        let albums = serde_json::to_string(&ids).unwrap_or_default();
        let app = self.backend.app.clone();
        self.backend.call(
            async move { library_command::get_mix_tracks(app.state(), library, "albums".into(), Some(albums), None, None, 100).await.unwrap_or_default() },
            |me, tracks| {
                if let Some(first) = tracks.first().map(|t| t.path.clone()) {
                    me.play_tracks_view(tracks, &first);
                }
                true
            },
        );
    }
}
