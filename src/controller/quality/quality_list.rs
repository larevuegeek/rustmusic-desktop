//! L'onglet Qualité : ouverture et réponse aux messages.

use crate::app::music_app::MusicApp;
use crate::commands::library::library_command;
use crate::models::app::Msg;
use crate::models::app::Route;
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
            QualityMsg::Open(pick) => self.handle(Msg::Go(Route::Quality(pick))),
            QualityMsg::Mix(pick) => {
                self.quality_mix(pick);
                true
            }
        }
    }

    /// Cent titres d'un niveau, ou d'un de ses groupes, tirés au hasard.
    fn quality_mix(&mut self, pick: QualityPick) {
        let Some(library) = self.data.library_id else { return };
        let ids: Vec<String> = self.data.albums.iter().filter(|a| pick.matches(a)).flat_map(|a| self.data.versions.cards_of(&a.id)).collect();
        if ids.is_empty() {
            return;
        }
        let app = self.backend.app.clone();
        self.backend.call(
            async move { library_command::get_tracks_by_albums(app.state(), library, ids).await.unwrap_or_default() },
            move |me, mut tracks| {
                let index = crate::mapper::shared::list_filters::albums_by_id(&me.data.albums);
                tracks.retain(|x| pick.keeps(x, x.album_id.as_deref().and_then(|id| index.get(me.data.versions.main_of(id))).copied()));
                let draw = crate::helper::random::random_sample(&tracks, 600);
                let tracks = crate::core::smart_playlist::mix_variety::diversify(draw, 100, |x| x.artist_id.clone());
                if let Some(first) = tracks.first().map(|t| t.path.clone()) {
                    me.play_tracks_view(tracks, &first);
                }
                true
            },
        );
    }
}
