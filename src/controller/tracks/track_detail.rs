//! La fiche d'un morceau : chargement des données et réponse aux messages.

use crate::models::tracks::*;
use crate::app::music_app::MusicApp;
use karbon_ui::intl::t;
use crate::models::app::Msg;
use crate::mapper::albums::album_detail::disc_order;
use crate::models::layout::ToastKind;
use crate::commands::library::library_command;

impl MusicApp {
    pub(crate) fn track_open(&mut self, id: String) {
        // Même album : ses titres restent affichés pendant le chargement.
        let guard = self.views.track.take().filter(|p| p.track.is_some());
        let album = guard.as_ref().map(|p| p.album.clone()).unwrap_or_default();
        let album_id = guard.as_ref().and_then(|p| p.track.as_ref()).and_then(|t| t.album_id.clone());
        self.views.track = Some(TrackPage { id: id.clone(), loading_state: true, track: None, credits: Vec::new(), album, writable: false });
        let app = self.backend.app.clone();
        let library = self.data.library_id.unwrap_or(0);
        let versions = self.data.versions.clone();
        self.backend.call(
            async move {
                let m = library_command::get_track(app.state(), id.clone()).await.ok();
                let c = library_command::get_track_artists(app.state(), id).await.unwrap_or_default();
                let path = m.as_ref().map(|m| m.path.clone()).unwrap_or_default();
                let tracks_list = match m.as_ref().and_then(|m| m.album_id.clone()) {
                    Some(a) => crate::controller::quality::versions::album_files(&app, library, versions.cards_of(&a)).await,
                    None => Vec::new(),
                };
                // Le titre de la fiche reste dans sa qualité.
                let tracks_list = versions.shown(tracks_list, Some(&path));
                (m, c, tracks_list)
            },
            move |me, (m, c, mut tracks_list)| {
                let Some(page) = me.views.track.as_mut() else { return false };
                tracks_list.sort_by(disc_order);
                page.loading_state = false;
                if m.as_ref().and_then(|m| m.album_id.clone()) != album_id || !tracks_list.is_empty() {
                    page.album = tracks_list;
                }
                let path = m.as_ref().map(|m| m.path.clone());
                page.track = m;
                page.credits = c;
                if let Some(path) = path {
                    me.check_writable(path.clone(), move |me, ok| {
                        let Some(page) = me.views.track.as_mut().filter(|p| p.track.as_ref().is_some_and(|t| t.path == path)) else { return false };
                        page.writable = ok;
                        ok
                    });
                }
                true
            },
        );
    }

    pub(crate) fn track_update(&mut self, msg: TrackMsg) -> bool {
        let Some(page) = self.views.track.as_ref() else { return false };
        let Some(track) = page.track.as_ref() else { return false };
        let path = track.path.clone();
        let title = track.title.clone();
        match msg {
            TrackMsg::Play => {
                let profile = self.data.profile_id().unwrap_or(0);
                let list = crate::controller::tracks::track_rows::to_queue(profile, &page.album);
                if list.is_empty() {
                    return self.handle(Msg::PlayPath(path));
                }
                self.play_list(list, &path);
            }
            TrackMsg::PlayNext => {
                let Some(x) = self.track_current().cloned() else { return false };
                let profile = self.data.profile_id().unwrap_or(0);
                if let Some(q) = crate::controller::tracks::track_rows::to_queue(profile, std::slice::from_ref(&x)).into_iter().next() {
                    self.queue_add_next(q);
                }
                self.toast(ToastKind::Success, t("track_view.queued_next"), Some(title));
            }
            TrackMsg::Like => return self.handle(Msg::Like(path)),
            TrackMsg::Reveal => return self.handle(Msg::Reveal(path)),
            TrackMsg::Menu => {
                let at = TrackMenuAt::Named(DETAIL_MORE.into());
                if let Some(x) = self.track_current().cloned() {
                    return self.track_menu_open(at, x, false);
                }
                // Hors d'un album : la ligne du morceau, lue par son chemin.
                let app = self.backend.app.clone();
                self.backend.call(
                    async move { crate::commands::playlist::playlist_view_command::get_tracks_view_by_paths(app.state(), vec![path]).await.unwrap_or_default() },
                    move |me, rows| match rows.into_iter().next() {
                        Some(x) => me.track_menu_open(at, x, false),
                        None => false,
                    },
                );
            }
            TrackMsg::Rate(stars) => {
                let rating = if track.rating == Some(stars) { None } else { Some(stars) };
                let id = track.id.clone();
                if let Some(p) = self.views.track.as_mut() {
                    if let Some(t) = p.track.as_mut() {
                        t.rating = rating;
                    }
                    for x in p.album.iter_mut().filter(|x| x.id == id) {
                        x.rating = rating;
                    }
                }
                self.rate_song(id, &path, rating);
            }
        }
        true
    }

    /// `queueState.addTrack` : juste après le morceau en cours.
    pub(crate) fn queue_add_next(&mut self, q: crate::entity::queue::queue_track::QueueTrack) {
        self.queue_insert_next(vec![q]);
    }

    /// Ces titres, dans cet ordre, juste après le morceau en cours.
    pub(crate) fn queue_insert_next(&mut self, mut added: Vec<crate::entity::queue::queue_track::QueueTrack>) {
        let profile = self.data.profile_id().unwrap_or(0);
        for q in &mut added {
            q.queue_id = uuid::Uuid::new_v4().to_string();
            q.profile_id = profile;
        }
        let queue = &mut self.data.queue;
        // Le titre en cours par son rang, le même morceau peut être deux fois dans la file.
        let current = self.data.player.path.as_deref().and_then(|path| {
            let at = usize::try_from(queue.current_index).ok().filter(|i| queue.tracks.get(*i).is_some_and(|x| x.path == path));
            at.or_else(|| queue.tracks.iter().position(|x| x.path == path))
        });
        let rank = current.map_or(queue.tracks.len(), |i| i + 1);
        queue.tracks.splice(rank..rank, added);
        self.queue_save();
    }
}
