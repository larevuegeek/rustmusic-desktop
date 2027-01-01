//! « Lancer un mix » depuis un morceau, un album ou un artiste (#138).

use karbon_ui::intl::{t, t_with};

use crate::app::music_app::MusicApp;
use crate::commands::library::library_command;
use crate::controller::mixes::mix_list::SIZE;
use crate::core::smart_playlist::related_mix::MixSeed;
use crate::models::layout::ToastKind;
use crate::models::library::CollectionSource;

impl MusicApp {
    /// Le mix d'une collection ; rien pour celles qui n'en font pas un.
    pub(crate) fn play_collection_mix(&mut self, source: CollectionSource, name: String) {
        let seed = match source {
            CollectionSource::Album { ref id, .. } => MixSeed::Album(self.data.versions.cards_of(id)),
            CollectionSource::Artist(id) => MixSeed::Artist(id),
            _ => return,
        };
        self.play_related_mix(seed, name);
    }

    /// Tire le mix, puis le joue à la place de la file ; `name` : ce dont il part.
    pub(crate) fn play_related_mix(&mut self, seed: MixSeed, name: String) {
        let Some(library) = self.data.library_id else { return };
        let app = self.backend.app.clone();
        self.backend.call(async move { library_command::get_related_mix(app.state(), library, seed, SIZE).await }, move |me, tracks| {
            match tracks {
                Ok(tracks) if !tracks.is_empty() => {
                    let tracks = me.data.versions.shown(tracks, None);
                    let detail = t_with("mix_view.started_desc", &[("n", &tracks.len().to_string()), ("name", &name)]);
                    let first = tracks[0].path.clone();
                    me.play_tracks_view(tracks, &first);
                    me.toast(ToastKind::Success, t("mix_view.started"), Some(detail));
                }
                Ok(_) => me.toast(ToastKind::Error, t("mix_view.start"), Some(t("mix_view.none_close"))),
                Err(e) => me.toast_error(t("notify.error"), e),
            }
            true
        });
    }
}

#[cfg(test)]
mod tests;
