//! Albums présents en plusieurs qualités : menu, choix, et bascule du titre en cours.

use crate::app::music_app::MusicApp;
use crate::app::AppHandle;
use crate::commands::library::{library_command, version_command};
use crate::commands::playback::player_command;
use crate::mapper::albums::album_detail::disc_order;
use crate::models::app::{Msg, Route, SettingsPage, Status};
use crate::models::quality::*;
use crate::query::track::track_list_row::TrackListRow;
use karbon_ui::intl::t;

/// Tous les fichiers de ces fiches d'un même album, dans l'ordre du disque.
pub(crate) async fn album_files(app: &AppHandle, library: i64, cards: Vec<String>) -> Vec<TrackListRow> {
    let mut tracks = library_command::get_tracks_by_albums(app.state(), library, cards).await.unwrap_or_default();
    tracks.sort_by(disc_order);
    tracks
}

/// Les qualités multiples d'une bibliothèque, hors du fil de l'interface.
pub(crate) async fn load_versions(app: &AppHandle, library: i64, policy: VersionPolicy) -> AlbumVersions {
    let rows = version_command::get_version_rows(app.state(), library).await.unwrap_or_else(|e| {
        log::error!("Qualités des albums : {e}");
        Vec::new()
    });
    crate::app::platform::runtime::spawn_blocking(move || AlbumVersions::build(&rows, policy)).await.unwrap_or_default()
}

impl MusicApp {
    /// Les qualités d'un même album sont réunies (réglage).
    pub(crate) fn merge_versions(&self) -> bool {
        self.data.flag_default_on("merge_versions")
    }

    pub(crate) fn version_policy(&self) -> VersionPolicy {
        VersionPolicy::parse(&self.setting_or_default("preferred_quality"))
    }

    /// Les pages ouvertes suivent les qualités choisies.
    pub(crate) fn versions_refresh(&mut self) {
        let versions = &self.data.versions;
        let mut reopen = None;
        if let Some(page) = self.views.album.as_mut() {
            let cards = versions.cards_of(&page.id);
            // Fiches réunies après l'ouverture de la page : leurs titres manquent encore.
            if cards.len() > 1 && !page.loading_state && cards.iter().any(|c| page.files.iter().all(|x| x.album_id.as_ref() != Some(c))) {
                reopen = Some(page.id.clone());
            }
            page.tracks = versions.shown(page.files.clone(), None);
        }
        if let Some(page) = self.views.artist.as_mut() {
            page.tracks = versions.shown(page.files.clone(), None);
        }
        if let Some(id) = reopen {
            self.album_open(id);
        }
    }

    pub(crate) fn version_update(&mut self, msg: VersionMsg) -> bool {
        match msg {
            VersionMsg::Open(scope, at) => {
                let again = self.views.version_menu.as_ref().is_some_and(|m| m.scope == scope);
                self.handle(Msg::CloseMenu);
                self.views.track_menu = None;
                self.views.version_menu = (!again).then_some(VersionMenu { at, scope });
            }
            VersionMsg::Close => return self.views.version_menu.take().is_some(),
            VersionMsg::Settings => {
                self.views.version_menu = None;
                return self.handle(Msg::Go(Route::Settings(SettingsPage::Audio)));
            }
            VersionMsg::Pick(i) => {
                let Some(menu) = self.views.version_menu.take() else { return false };
                match menu.scope {
                    VersionScope::Album(id) => self.album_version_pick(&id, i),
                    VersionScope::Song(path) => self.song_version_pick(&path, i),
                    VersionScope::Playing => {
                        let Some(path) = self.data.player.path.clone() else { return true };
                        self.song_version_pick(&path, i);
                    }
                }
            }
        }
        true
    }

    fn album_version_pick(&mut self, id: &str, i: usize) {
        let versions = &mut self.data.versions;
        let Some(&album) = versions.by_album.get(id) else { return };
        let group = &mut versions.albums[album];
        let Some(sound) = group.offers.get(i).map(|o| o.sound.key()) else { return };
        group.choice = Some(sound.clone());
        let cards = group.cards.clone();
        for file in versions.songs.iter_mut().filter(|s| s.album == album).flat_map(|s| &mut s.files) {
            file.picked = false;
        }
        self.versions_refresh();
        self.queue_follow_album(album);
        let app = self.backend.app.clone();
        self.backend.call(async move { version_command::set_album_version(app.state(), cards, Some(sound)).await }, |me, r| match r {
            Ok(()) => false,
            Err(e) => {
                me.toast_error(t("notify.error"), e);
                true
            }
        });
    }

    fn song_version_pick(&mut self, path: &str, i: usize) {
        let versions = &mut self.data.versions;
        let Some(&index) = versions.by_path.get(path) else { return };
        let Some(file) = versions.songs[index].files.get(i).cloned() else { return };
        for f in &mut versions.songs[index].files {
            f.picked = false;
        }
        // Revenir à la qualité de l'album, c'est ne plus rien choisir pour ce titre.
        let picked = versions.chosen(path).is_none_or(|f| f.path != file.path);
        for f in &mut versions.songs[index].files {
            f.picked = picked && f.path == file.path;
        }
        let ids: Vec<String> = versions.songs[index].files.iter().map(|f| f.id.clone()).collect();
        let playing = self.data.player.path.as_deref().is_some_and(|p| self.data.versions.same_song(p, path));
        self.versions_refresh();
        if playing {
            self.switch_playing(&file);
        }
        let app = self.backend.app.clone();
        let chosen = picked.then_some(file.id);
        self.backend.call(async move { version_command::set_song_version(app.state(), ids, chosen).await }, |me, r| match r {
            Ok(()) => false,
            Err(e) => {
                me.toast_error(t("notify.error"), e);
                true
            }
        });
    }

    /// L'album écouté change de qualité : le titre en cours et la suite de la file aussi.
    fn queue_follow_album(&mut self, album: usize) {
        let versions = &self.data.versions;
        let Some(playing) = self.data.player.path.clone() else { return };
        let Some(file) = versions.song(&playing).filter(|s| s.album == album).and_then(|_| versions.chosen(&playing)).cloned() else { return };
        let current = usize::try_from(self.data.queue.current_index).unwrap_or(0);
        for q in self.data.queue.tracks.iter_mut().skip(current + 1) {
            if let Some(f) = versions.song(&q.path).filter(|s| s.album == album).and_then(|_| versions.chosen(&q.path)) {
                q.path = f.path.clone();
                q.duration = Some(f.duration);
            }
        }
        self.data.player.announced_next = None;
        self.switch_playing(&file);
        self.queue_save();
    }

    /// Le titre en cours passe à ce fichier, à la même position.
    fn switch_playing(&mut self, file: &VersionFile) {
        let Some(playing) = self.data.player.path.clone().filter(|p| *p != file.path) else { return };
        if self.data.player.radio.is_some() {
            return;
        }
        if let Some(q) = usize::try_from(self.data.queue.current_index).ok().and_then(|i| self.data.queue.tracks.get_mut(i)).filter(|q| q.path == playing) {
            q.path = file.path.clone();
            q.duration = Some(file.duration);
        }
        self.queue_save();
        let player = &mut self.data.player;
        let position = if file.duration > 0. && player.position >= file.duration - 1. { 0. } else { player.position };
        player.path = Some(file.path.clone());
        player.duration = file.duration;
        player.position = position;
        player.audio = None;
        player.pipeline = None;
        player.announced_next = None;
        let app = self.backend.app.clone();
        let path = file.path.clone();
        match self.data.player.status {
            Status::Playing => self.restart_current(position),
            // Repris à la lecture : l'ancien fichier ne doit plus être celui du moteur.
            Status::Paused => self.data.player.stale_output = true,
            Status::Ready | Status::Ended => {}
        }
        self.backend.call(async move { (player_command::open_file(app, path.clone()).await, path) }, |me, (audio, path)| {
            if me.data.player.path.as_deref() != Some(path.as_str()) {
                return false;
            }
            me.data.player.audio = Some(audio);
            true
        });
    }

    /// La note d'un titre vaut pour toutes ses qualités.
    pub(crate) fn rate_song(&mut self, id: String, path: &str, rating: Option<f64>) {
        let ids = self.data.versions.song(path).map_or_else(|| vec![id], |s| s.files.iter().map(|f| f.id.clone()).collect());
        for id in &ids {
            self.set_rating_in_views(id, rating);
        }
        let app = self.backend.app.clone();
        self.backend.fire(async move {
            for id in ids {
                let _ = library_command::set_track_rating(app.state(), id, rating).await;
            }
        });
    }
}
