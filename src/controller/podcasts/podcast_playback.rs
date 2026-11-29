//! L'épisode en cours : chapitres et vitesse de lecture.

use crate::app::music_app::MusicApp;
use crate::commands::online::podcast_command;
use crate::mapper::podcasts::{SPEED_MAX, SPEED_MIN};
use crate::models::podcasts::EpisodePlayback;

impl MusicApp {
    /// Un épisode commence (ou la lecture le quitte) : ses chapitres et sa vitesse sont lus.
    pub(crate) fn episode_sync(&mut self) -> bool {
        let path = self.data.player.path.clone().filter(|_| self.mini_episode());
        if path == self.views.episode.path {
            return false;
        }
        self.views.episode = EpisodePlayback { path: path.clone(), ..Default::default() };
        if matches!(self.menu, Some(crate::models::app::Menu::Popup("player.speed" | "player.chapters"))) {
            self.menu = None;
        }
        let Some(path) = path else { return true };
        let app = self.backend.app.clone();
        let wanted = path.clone();
        self.backend.call(
            async move {
                let speed = podcast_command::podcast_speed(app.state(), path.clone()).await;
                let chapters = podcast_command::podcast_chapters(app.state(), path).await.unwrap_or_default();
                (speed, chapters)
            },
            move |me, (speed, chapters)| {
                if me.views.episode.path.as_deref() != Some(wanted.as_str()) {
                    return false;
                }
                me.views.episode.speed = Some(speed.unwrap_or(1.));
                me.views.episode.chapters = chapters;
                true
            },
        );
        true
    }

    /// Nouvelle vitesse : appliquée tout de suite, retenue pour l'émission.
    pub(crate) fn episode_speed(&mut self, speed: f32) {
        let Some(path) = self.views.episode.path.clone() else { return };
        let speed = (speed.clamp(SPEED_MIN, SPEED_MAX) * 100.).round() / 100.;
        self.views.episode.speed = Some(speed);
        let app = self.backend.app.clone();
        self.backend.fire(async move {
            if let Err(e) = podcast_command::podcast_set_speed(app.state(), path, speed).await {
                log::warn!("Vitesse de l'épisode : {e}");
            }
        });
    }

    /// Aperçu hors écran : l'épisode chargé en pause, sans rien jouer.
    pub(crate) fn episode_preview(&mut self, path: String) {
        self.data.player.path = Some(path.clone());
        self.data.player.status = crate::models::app::Status::Paused;
        let app = self.backend.app.clone();
        self.backend.call(async move { crate::commands::playback::player_command::open_file(app, path).await }, |me, audio| {
            me.data.player.duration = f64::from(audio.duration);
            me.data.player.position = (me.data.player.duration / 3.).min(300.);
            me.data.player.audio = Some(audio);
            me.episode_sync();
            true
        });
    }

    /// Le début du chapitre `i`.
    pub(crate) fn episode_chapter(&mut self, i: usize) {
        let Some(start) = self.views.episode.chapters.get(i).map(|c| c.start) else { return };
        self.seek(start);
    }
}
