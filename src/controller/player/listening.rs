//! Suivi d'une écoute : historique, compteur d'écoutes, services d'écoute (ListenBrainz,
//! Last.fm), position enregistrée et reprise.

use std::path::Path;

use crate::app::music_app::MusicApp;
use crate::commands::library::library_command;
use crate::commands::online::{podcast_command, scrobble_command};
use crate::commands::playback::recent_command;
use crate::app::platform::app_state::AppState;
use crate::service::external_server::session_service;
use crate::mapper::player::listening::{listen_threshold, resume_point, scrobble_threshold};

/// Écart entre deux enregistrements de la position (une écriture disque).
const SAVE_EVERY: f64 = 5.;

impl MusicApp {
    /// Un morceau commence (lancé, ou enchaîné par le moteur) : il entre dans l'historique et
    /// part en « en cours » vers les services d'écoute ; ses compteurs repartent de zéro.
    pub(crate) fn listen_started(&mut self) {
        let player = &mut self.data.player;
        player.saved_position = 0.;
        player.counted = false;
        player.scrobbled = false;
        player.loops.played = 0.;
        player.listen_started_at = chrono::Utc::now().timestamp();
        let (Some(profile), Some(path)) = (self.data.profile_id(), self.data.player.path.clone()) else {
            return;
        };
        let app = self.backend.app.clone();
        self.backend.call(
            async move {
                let _ = recent_command::insert_recent_file(app.state(), profile, path.clone()).await;
                let _ = scrobble_command::scrobble_now_playing(app.state(), profile, path.clone()).await;
                // Morceau d'un serveur : il apprend ce qui joue, et suit l'écoute jusqu'au bout.
                session_service::started(&app.state::<AppState>().pool, &path).await;
            },
            |me, ()| {
                me.load_recent();
                false
            },
        );
    }

    /// Pendant la lecture : la position est enregistrée toutes les 5 s, l'écoute compte à son
    /// seuil, et part vers les services d'écoute au leur.
    pub(crate) fn listen_progress(&mut self) {
        let Some(path) = self.data.player.path.clone() else { return };
        let (position, duration) = (self.data.player.position, self.data.player.duration);
        let profile = self.data.profile_id();
        let app = self.backend.app.clone();

        if (position - self.data.player.saved_position).abs() >= SAVE_EVERY {
            self.data.player.saved_position = position;
            let (app, path) = (app.clone(), path.clone());
            let duration = (duration > 0.).then_some(duration);
            self.backend.fire(async move {
                let _ = recent_command::save_playback_position(app.state(), profile.unwrap_or(0), path.clone(), position, duration).await;
                session_service::progress(&app.state::<AppState>().pool, &path, position).await;
            });
        }

        let threshold = listen_threshold(duration, self.data.setting("listen_threshold").unwrap_or("auto"));
        // Boucle A-B : les tours déjà joués comptent, dans la même écoute.
        let heard = position + self.data.player.loops.played;
        if !self.data.player.counted && heard >= threshold {
            self.data.player.counted = true;
            let (app, path) = (app.clone(), path.clone());
            self.backend.call(
                async move {
                    if let Err(e) = library_command::mark_track_played(app.state(), path).await {
                        log::warn!("{e}");
                    }
                },
                // Les statistiques (page et accueil) comptent cette écoute tout de suite.
                |me, ()| {
                    me.refresh_stats();
                    false
                },
            );
        }

        if !self.data.player.scrobbled && scrobble_threshold(duration).is_some_and(|t| heard >= t) {
            self.data.player.scrobbled = true;
            let Some(profile) = profile else { return };
            let started = self.data.player.listen_started_at;
            self.backend.fire(async move {
                let _ = scrobble_command::scrobble_listen(app.state(), profile, path, started).await;
            });
        }
    }

    /// Où reprendre `path` : un épisode à sa position enregistrée ; un morceau seulement à la
    /// première lecture de la session, avec « Reprendre la lecture » activé.
    pub(crate) fn resume_when_ready(&mut self, path: &str) {
        let first = !self.data.player.resumed_once;
        self.data.player.resumed_once = true;
        if crate::core::podcast::download::is_episode_path(Path::new(path)) {
            let app = self.backend.app.clone();
            let episode = path.to_string();
            let request = episode.clone();
            self.backend.call(
                async move { podcast_command::podcast_resume_position(app.state(), request).await },
                move |me, saved| {
                    let Some(at) = saved.ok().flatten().and_then(|p| resume_point(p, None)) else { return false };
                    // Un autre morceau a pu être lancé entre-temps.
                    if me.data.player.path.as_deref() != Some(episode.as_str()) {
                        return false;
                    }
                    if me.data.player.preparing {
                        me.data.player.seek_when_ready = Some((episode, at));
                    } else {
                        me.seek(at);
                    }
                    true
                },
            );
            return;
        }
        if !first || !self.data.flag_default_on("resume_playback") {
            return;
        }
        let recent = self.data.recent.iter().find(|r| r.path == path);
        let saved = recent.and_then(|r| resume_point(r.last_position, r.duration));
        if let Some(at) = saved {
            self.data.player.seek_when_ready = Some((path.to_string(), at));
            // Reprise passé le seuil : l'écoute a déjà été comptée à la session précédente.
            let duration = recent.and_then(|r| r.duration).unwrap_or(self.data.player.duration);
            let threshold = listen_threshold(duration, self.data.setting("listen_threshold").unwrap_or("auto"));
            self.data.player.counted = at >= threshold;
        }
    }
}
