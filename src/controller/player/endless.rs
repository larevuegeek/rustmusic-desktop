//! Lecture sans fin (#139) : au dernier titre de la file, des titres proches la prolongent.

use crate::app::music_app::MusicApp;
use crate::commands::library::library_command;
use crate::models::app::{SleepTimer, Status};

pub(crate) const KEY: &str = "endless_play";
/// Titres ajoutés à la fois.
const STEP: i64 = 20;

impl MusicApp {
    /// Le dernier titre de la file passe : la suite arrive pendant qu'il joue, à temps pour
    /// l'enchaînement sans blanc. Une seule demande par titre : une suite retirée ne revient
    /// pas aussitôt.
    pub(crate) fn endless_sync(&mut self) {
        let Some(last) = self.endless_anchor() else { return };
        let on_it = self.data.player.status == Status::Playing && self.data.current_track().map(|t| &t.path) == self.data.player.path.as_ref();
        if on_it && self.sleep_timer != Some(SleepTimer::TrackEnd) && self.views.endless.asked.as_ref() != Some(&last) {
            self.endless_ask(last);
        }
    }

    /// Fin de la file : la suite se lance dès qu'elle arrive.
    pub(crate) fn endless_resume(&mut self) {
        let Some(last) = self.endless_anchor() else { return };
        self.views.endless.play = true;
        if !self.views.endless.pending {
            self.endless_ask(last);
        }
    }

    /// Le titre en cours, quand l'option est active et que rien ne le suit.
    fn endless_anchor(&self) -> Option<String> {
        let wanted = self.data.flag(KEY) && self.data.player.radio.is_none() && self.data.following().is_none();
        self.data.current_track().filter(|_| wanted).map(|t| t.queue_id.clone())
    }

    fn endless_ask(&mut self, last: String) {
        let libraries: Vec<i64> = self.data.libraries.iter().map(|l| l.id).collect();
        let queue: Vec<String> = self.data.queue.tracks.iter().map(|t| t.path.clone()).collect();
        let current = self.data.library_id.unwrap_or(0);
        self.views.endless.asked = Some(last.clone());
        self.views.endless.pending = true;
        let app = self.backend.app.clone();
        self.backend.call(async move { library_command::get_more_like(app.state(), libraries, current, queue, STEP).await }, move |me, tracks| {
            me.views.endless.pending = false;
            let play = std::mem::take(&mut me.views.endless.play);
            let tracks = tracks.unwrap_or_else(|e| {
                log::warn!("Lecture sans fin : {e}");
                Vec::new()
            });
            // Option coupée, file changée ou répétition activée entre-temps.
            if tracks.is_empty() || me.endless_anchor().as_ref() != Some(&last) {
                return false;
            }
            let next = me.data.queue.tracks.len();
            let tracks = me.data.versions.shown(tracks, None);
            me.enqueue_views(&tracks);
            if play && me.data.player.status == Status::Ended {
                me.play_index(next);
            }
            true
        });
    }
}

#[cfg(test)]
mod tests;
