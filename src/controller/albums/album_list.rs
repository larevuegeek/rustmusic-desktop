//! La page des albums : ouverture, recherche, filtres, défilement et réponse aux messages.

use crate::models::albums::*;
use crate::models::app::Msg;
use std::time::Duration;
use crate::app::music_app::MusicApp;

impl MusicApp {
    pub(crate) fn albums_open(&mut self) {
        let Some(library) = self.data.library_id else { return };
        if !self.views.albums.as_ref().is_some_and(|p| p.library_id == library) {
            self.views.albums = Some(AlbumsPage::new(library));
        }
    }

    pub(crate) fn albums_search(&mut self, value: String) -> bool {
        let Some(page) = self.views.albums.as_mut() else { return false };
        page.search = value;
        page.search_gen += 1;
        let n = page.search_gen;
        self.backend.call(async { tokio::time::sleep(Duration::from_millis(200)).await }, move |me, ()| {
            me.handle(Msg::Albums(AlbumsMsg::SearchSettled(n)))
        });
        true
    }

    pub(crate) fn albums_update(&mut self, msg: AlbumsMsg) -> bool {
        let export = self.export;
        match msg {
            AlbumsMsg::View(mode) => {
                self.views.view_mode = mode;
                self.set_setting("view_mode", if mode == ViewMode::List { "list" } else { "grid" });
                return true;
            }
            AlbumsMsg::Play(id) => {
                self.play_album(id);
                return true;
            }
            AlbumsMsg::Enqueue(id) => {
                self.enqueue_album(id);
                return true;
            }
            _ => {}
        }
        if let AlbumsMsg::Range(range) = msg {
            let Some(page) = self.views.albums.as_mut() else { return false };
            return page.window.requested(range, export);
        }
        let letter_index = match &msg {
            AlbumsMsg::Letter(l) => self.albums_filtered().iter().position(|(_, x)| x == l),
            _ => None,
        };
        let Some(page) = self.views.albums.as_mut() else { return false };
        let mut reset = true;
        match msg {
            AlbumsMsg::Sort(k) => {
                page.sort = k;
                self.menu = None;
            }
            AlbumsMsg::Filter(m) => {
                if !page.filters.apply(m) {
                    return true;
                }
            }
            AlbumsMsg::ClearFilters => {
                page.search.clear();
                page.search_term.clear();
                page.filters = Default::default();
            }
            AlbumsMsg::SearchSettled(n) => {
                if n != page.search_gen {
                    return false;
                }
                page.search_term = page.search.clone();
            }
            AlbumsMsg::Letter(_) => {
                let Some(i) = letter_index else { return false };
                page.window.jump(i);
                reset = false;
            }
            AlbumsMsg::Range(..) => unreachable!("traité plus haut"),
            _ => {}
        }
        if reset {
            page.window.reset();
        }
        true
    }

    /// Les morceaux de l'album à la fin de la file.
    pub(crate) fn enqueue_album(&mut self, album_id: String) {
        let Some(library) = self.data.library_id else { return };
        let app = self.backend.app.clone();
        let cards = self.data.versions.cards_of(&album_id);
        self.backend.call(
            async move { crate::controller::quality::versions::album_files(&app, library, cards).await },
            move |me, tracks| {
                me.enqueue_views(&me.data.versions.shown(tracks, None));
                true
            },
        );
    }

    /// `queueState.enqueue` : ces morceaux à la fin de la file.
    pub(crate) fn enqueue_views(&mut self, tracks: &[crate::query::track::track_list_row::TrackListRow]) {
        let profile = self.data.profile_id().unwrap_or(0);
        let mut added = crate::controller::tracks::track_rows::to_queue(profile, tracks);
        for t in added.iter_mut() {
            t.queue_id = uuid::Uuid::new_v4().to_string();
        }
        self.enqueue(added);
    }

    /// Ces titres, déjà identifiés, à la fin de la file.
    pub(crate) fn enqueue(&mut self, added: Vec<crate::entity::queue::queue_track::QueueTrack>) {
        let profile = self.data.profile_id().unwrap_or(0);
        self.data.queue.tracks.extend(added);
        for (i, t) in self.data.queue.tracks.iter_mut().enumerate() {
            t.profile_id = profile;
            t.position = i as i32;
        }
        let all = self.data.queue.tracks.clone();
        let app = self.backend.app.clone();
        self.backend.fire(async move {
            let _ = crate::commands::playback::queue_command::replace_queue_tracks(app.state(), profile, all).await;
        });
    }
}
