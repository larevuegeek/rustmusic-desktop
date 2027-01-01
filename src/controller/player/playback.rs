//! Lecture : file, morceau en cours, pause, suivant, précédent, horloge.

use std::time::Instant;
use crate::models::app::Status;
use crate::models::app::SleepTimer;
use crate::models::player::VolumeWheel;
use crate::commands::library::library_command;
use crate::commands::playback::{player_command, queue_command, volume_command};
use crate::entity::queue::queue_track::QueueTrack;
use karbon_ui::ui::prelude::*;
use crate::app::music_app::*;
use crate::controller::quality::versions::album_files;
use crate::models::app::Msg;
use crate::query::track::track_list_row::TrackListRow;

/// Au-delà, juste après un enchaînement, la position lue est celle du morceau précédent.
const STALE_AFTER_ADVANCE: f64 = 2.;

impl MusicApp {
    // ─── Lecture ────────────────────────────────────────────────────────────

    pub(crate) fn set_status(&mut self, status: Status) {
        self.data.player.status = status;
        self.backend.set_playing(status == Status::Playing || self.data.player.radio.as_ref().is_some_and(|r| !r.stopped()));
        player_command::set_sleep_blocked(status == Status::Playing && self.data.flag_default_on("prevent_sleep"));
        self.media_controls_sync();
        self.track_notification_sync();
    }

    /// Lance le morceau `index` de la file.
    pub(crate) fn play_index(&mut self, index: usize) {
        let Some(track) = self.data.queue.tracks.get(index).cloned() else {
            return;
        };
        self.queue_moved_to(index);
        if let Some(profile) = self.data.profile_id() {
            let app = self.backend.app.clone();
            self.backend.fire(async move {
                let _ = queue_command::update_queue_state_index(app.state(), profile, index as i32).await;
            });
        }
        self.play_now(track.path, track.duration.unwrap_or(0.));
    }

    /// Remplace la file par `tracks` et lance celui dont le chemin est `path`.
    pub(crate) fn play_list(&mut self, tracks: Vec<QueueTrack>, path: &str) {
        let Some(profile) = self.data.profile_id() else {
            return;
        };
        let mut index = tracks.iter().position(|t| t.path == path).unwrap_or(0);
        self.views.queue_window.reset();
        let mut tracks = tracks;
        for (i, t) in tracks.iter_mut().enumerate() {
            t.profile_id = profile;
            t.position = i as i32;
            if t.queue_id.is_empty() {
                t.queue_id = uuid::Uuid::new_v4().to_string();
            }
        }
        // Aléatoire : le morceau choisi d'abord, le reste mélangé ; l'ordre de la liste est
        // gardé pour le jour où l'aléatoire est coupé.
        if self.data.queue.is_shuffled {
            self.views.queue_before_shuffle = Some(tracks.clone());
            tracks = crate::mapper::player::queue::shuffled(&tracks, Some(index));
            index = 0;
        } else {
            self.views.queue_before_shuffle = None;
        }
        self.data.queue.tracks = tracks;
        self.queue_save();
        self.play_index(index);
    }

    /// Aléatoire : la file est mélangée, le morceau en cours en tête ; en le quittant, elle
    /// reprend son ordre d'avant, le morceau en cours gardé.
    pub(crate) fn toggle_shuffle(&mut self) {
        use crate::mapper::player::queue::{shuffled, unshuffled};
        let on = !self.data.queue.is_shuffled;
        self.data.queue.is_shuffled = on;
        let current = usize::try_from(self.data.queue.current_index).ok().filter(|i| *i < self.data.queue.tracks.len());
        let current_id = current.map(|i| self.data.queue.tracks[i].queue_id.clone());
        let reordered = if on {
            self.views.queue_before_shuffle = Some(self.data.queue.tracks.clone());
            Some(shuffled(&self.data.queue.tracks, current))
        } else {
            self.views.queue_before_shuffle.take().map(|original| unshuffled(&original, &self.data.queue.tracks))
        };
        let Some(profile) = self.data.profile_id() else { return };
        let app = self.backend.app.clone();
        let Some(tracks) = reordered else {
            self.backend.fire(async move {
                let _ = queue_command::update_queue_state_shuffled(app.state(), profile, on).await;
            });
            return;
        };
        let index = current_id
            .and_then(|id| tracks.iter().position(|t| t.queue_id == id))
            .unwrap_or(0) as i32;
        self.data.queue.tracks = tracks.clone();
        self.data.queue.current_index = index;
        self.queue_touched();
        self.queue_place();
        self.backend.fire(async move {
            let _ = queue_command::replace_queue_tracks(app.state(), profile, tracks).await;
            let _ = queue_command::update_queue_state_index(app.state(), profile, index).await;
            let _ = queue_command::update_queue_state_shuffled(app.state(), profile, on).await;
        });
    }

    /// Sans lecture en cours, la file devient `tracks` et le morceau
    /// est chargé dans le lecteur, sans démarrer.
    pub(crate) fn select_track(&mut self, tracks: Vec<QueueTrack>, path: &str) {
        if matches!(self.data.player.status, Status::Playing | Status::Paused) {
            return;
        }
        let Some(profile) = self.data.profile_id() else { return };
        let index = tracks.iter().position(|t| t.path == path).unwrap_or(0);
        let mut tracks = tracks;
        for (i, t) in tracks.iter_mut().enumerate() {
            t.profile_id = profile;
            t.position = i as i32;
            if t.queue_id.is_empty() {
                t.queue_id = uuid::Uuid::new_v4().to_string();
            }
        }
        self.data.queue.tracks = tracks.clone();
        self.data.queue.current_index = index as i32;
        self.queue_touched();
        let app = self.backend.app.clone();
        self.backend.fire(async move {
            let _ = queue_command::replace_queue_tracks(app.state(), profile, tracks).await;
            let _ = queue_command::update_queue_state_index(app.state(), profile, index as i32).await;
        });
        self.radio_detach();
        self.data.player.path = None;
        self.data.player.audio = None;
        self.data.player.position = 0.;
        self.restore_current_track();
    }

    /// Lance ce chemin dans le moteur et charge sa fiche.
    pub(crate) fn play_now(&mut self, path: String, duration: f64) {
        self.radio_detach();
        self.data.player.path = Some(path.clone());
        self.data.player.closed = false;
        self.data.player.audio = None;
        self.data.player.position = 0.;
        self.data.player.duration = duration;
        self.data.player.preparing = true;
        self.data.player.seek_when_ready = None;
        self.data.player.stale_output = false;
        self.data.player.resuming_at = None;
        self.set_status(Status::Playing);
        let app = self.backend.app.clone();
        let details_path = path.clone();
        let resumed = path.clone();
        self.backend.call(
            async move {
                // Le DAC reste tenu après l'arrêt (karbon-audio, 5 s en exclusif et en DSD).
                // Un morceau en cours : le moteur basculerait lecture/pause au lieu de changer
                // de fichier (`playback::play`).
                player_command::stop_play().await;
                let audio = player_command::open_file(app.clone(), details_path.clone()).await;
                player_command::play_file(app, details_path).await;
                audio
            },
            move |me, audio| {
                if me.data.player.path.as_deref() == Some(path.as_str()) {
                    if me.data.player.duration <= 0. {
                        me.data.player.duration = f64::from(audio.duration);
                    }
                    me.data.player.audio = Some(audio);
                }
                true
            },
        );
        // Après `listen_started`, qui remet les compteurs à zéro : la reprise peut marquer
        // l'écoute comme déjà comptée.
        self.listen_started();
        self.resume_when_ready(&resumed);
    }

    pub(crate) fn toggle_play(&mut self) {
        if self.data.player.radio.is_some() {
            return self.radio_toggle();
        }
        if self.data.player.status == Status::Paused && self.data.player.stale_output {
            self.data.player.pause_seq += 1;
            self.restart_current(self.data.player.position);
            return;
        }
        if self.data.player.path.is_some() {
            let next = match self.data.player.status {
                Status::Playing => Status::Paused,
                Status::Paused => Status::Playing,
                Status::Ready | Status::Ended => {
                    // Fin de morceau ou démarrage : relancer le courant.
                    if let Some(index) = usize::try_from(self.data.queue.current_index).ok() {
                        self.play_index(index);
                    } else if let Some(path) = self.data.player.path.clone() {
                        self.play_now(path, self.data.player.duration);
                    }
                    return;
                }
            };
            self.set_status(next);
            self.backend.fire(async { player_command::pause_play().await });
            self.data.player.pause_seq += 1;
            // Reprise : la sortie rendue en pause peut ne pas se rouvrir (`resume_failed`).
            self.data.player.resuming_at = (next == Status::Playing).then_some(self.data.player.position);
        } else if !self.data.queue.tracks.is_empty() {
            let index = usize::try_from(self.data.queue.current_index).unwrap_or(0);
            self.play_index(index.min(self.data.queue.tracks.len() - 1));
        }
    }

    pub(crate) fn stop(&mut self) {
        if self.data.player.radio.is_some() {
            return self.radio_stop();
        }
        self.set_status(Status::Ready);
        self.data.player.position = 0.;
        self.backend.fire(async { player_command::stop_play().await });
        let app = self.backend.app.clone();
        self.backend.fire(async move {
            crate::service::external_server::session_service::stopped(&app.state::<crate::app::platform::app_state::AppState>().pool).await;
        });
    }

    /// Le morceau quitte le lecteur : plus de rang courant dans la file, rien de chargé.
    pub(crate) fn close_track(&mut self) {
        if self.data.player.radio.is_some() {
            return self.radio_stop();
        }
        self.stop();
        let player = &mut self.data.player;
        player.path = None;
        player.audio = None;
        player.duration = 0.;
        player.preparing = false;
        player.seek_when_ready = None;
        player.stale_output = false;
        player.announced_next = None;
        player.closed = true;
        self.data.queue.current_index = -1;
        if let Some(profile) = self.data.profile_id() {
            let app = self.backend.app.clone();
            self.backend.fire(async move {
                let _ = queue_command::update_queue_state_index(app.state(), profile, -1).await;
            });
        }
        // Le système garderait le titre fermé : les contrôles se rouvrent à la prochaine lecture.
        self.media_controls_clear();
    }

    pub(crate) fn next(&mut self) {
        if self.data.player.radio.is_some() {
            return self.radio_step(true);
        }
        let n = self.data.queue.tracks.len();
        if n == 0 {
            return;
        }
        let current = usize::try_from(self.data.queue.current_index).unwrap_or(0);
        if current + 1 < n {
            self.play_index(current + 1);
        } else if self.data.queue.repeat_mode == "all" {
            self.play_index(0);
        } else {
            self.stop();
            self.set_status(Status::Ended);
            self.endless_resume();
        }
    }

    pub(crate) fn previous(&mut self) {
        if self.data.player.radio.is_some() {
            return self.radio_step(false);
        }
        if self.data.player.position > 3. {
            self.seek(0.);
            return;
        }
        let current = usize::try_from(self.data.queue.current_index).unwrap_or(0);
        if current > 0 {
            self.play_index(current - 1);
        } else {
            self.seek(0.);
        }
    }

    pub(crate) fn seek(&mut self, position: f64) {
        // Durée inconnue : rien ne borne le saut, le lecteur s'arrête à la vraie fin.
        let duration = self.data.player.duration;
        let position = position.clamp(0., if duration > 0. { duration } else { f64::MAX });
        self.data.player.position = position;
        self.backend.fire(async move { player_command::seek_to(position).await });
        self.media_controls_sync();
        self.views.lyrics.clicked = None;
    }

    /// `playback-ended` : le morceau suivant, selon la répétition.
    pub(crate) fn on_track_ended(&mut self, path: &str) {
        if self.data.player.path.as_deref() != Some(path) {
            return;
        }
        if self.data.player.radio.is_some() {
            return self.radio_lost();
        }
        if self.sleep_timer == Some(SleepTimer::TrackEnd) {
            self.sleep_timer = None;
            self.stop();
            return;
        }
        if self.data.queue.repeat_mode == "one" {
            if let Ok(index) = usize::try_from(self.data.queue.current_index) {
                self.play_index(index);
                return;
            }
        }
        self.next();
    }

    pub(crate) fn set_volume(&mut self, volume: u8) {
        self.data.volume = volume;
        self.backend.fire(async move { volume_command::set_volume(volume).await });
    }

    /// Molette sur le volume : un cran, ou une part de cran au pavé tactile.
    pub(crate) fn volume_wheel(&mut self, wheel: VolumeWheel) -> bool {
        let Some(volume) = self.views.volume_wheel.volume(self.data.volume, wheel) else { return false };
        self.set_volume(volume);
        true
    }

    /// Sourdine, ou retour au volume d'avant (80 % s'il était déjà nul).
    pub(crate) fn toggle_mute(&mut self) {
        let volume = self.data.volume;
        if volume == 0 {
            let before = self.data.player.volume_before_mute;
            self.set_volume(if before > 0 { before } else { 80 });
        } else {
            self.data.player.volume_before_mute = volume;
            self.set_volume(0);
        }
    }

    /// Annonce au moteur le morceau qui suivra, dès qu'il change : il le précharge pour la
    /// lecture sans blanc, ou le prépare sur le lecteur réseau. Rien après une minuterie
    /// « fin du morceau ».
    pub(crate) fn sync_next_track(&mut self) {
        let next = match self.sleep_timer {
            Some(SleepTimer::TrackEnd) => None,
            _ if self.data.player.path.is_none() || self.data.player.radio.is_some() => None,
            // Une boucle A-B ne quitte pas le titre.
            _ if self.loop_range().is_some() => None,
            _ => self.data.following().map(|(_, t)| t.path.clone()),
        };
        if self.data.player.announced_next.as_ref() == Some(&next) {
            return;
        }
        self.data.player.announced_next = Some(next.clone());
        let app = self.backend.app.clone();
        self.backend.fire(async move {
            if let Err(e) = crate::commands::audio::audio_command::set_next_track(app.state(), next).await {
                log::warn!("⏭  Morceau suivant non annoncé : {e}");
            }
        });
    }

    pub(crate) fn tick(&mut self) -> bool {
        self.loop_sync();
        self.endless_sync();
        self.sync_next_track();
        self.media_controls_sync();
        self.track_notification_sync();
        if let Some(end) = self.sleep_end {
            if Instant::now() >= end {
                self.sleep_timer = None;
                self.sleep_end = None;
                if self.playing() {
                    self.toggle_play();
                }
            }
        }
        // Radio : ni position, ni paroles, ni écoute comptée ; l'état du flux.
        if self.data.player.radio.is_some() {
            self.radio_poll();
            return self.sleep_end.is_some();
        }
        let lyrics = self.lyrics_sync() | self.sidebar_sync() | self.episode_sync();
        self.backend.set_fast(self.lyrics_fast());
        if !self.playing() || self.data.player.preparing {
            return self.sleep_end.is_some() || lyrics;
        }
        let (position, duration) = crate::commands::playback::playback::progress();
        // Juste après un enchaînement, une position avancée est celle de l'ancien morceau :
        // elle compterait l'écoute du nouveau et fausserait sa reprise.
        if let Some(at) = self.data.player.advanced_at {
            if position > STALE_AFTER_ADVANCE && at.elapsed() < std::time::Duration::from_secs(2) {
                return self.sleep_end.is_some() || lyrics;
            }
            self.data.player.advanced_at = None;
        }
        let changed = (position - self.data.player.position).abs() >= 0.05
            || (duration > 0. && (duration - self.data.player.duration).abs() > 0.5);
        self.loop_turn(self.data.player.position, position);
        self.data.player.position = position;
        if duration > 0. {
            self.data.player.duration = duration;
        }
        // La lecture a bien repris : une erreur plus tard n'est plus un échec de reprise.
        if self.data.player.resuming_at.is_some_and(|at| position > at + 1.) {
            self.data.player.resuming_at = None;
        }
        self.listen_progress();
        changed || self.sleep_end.is_some()
    }
}

impl MusicApp {
    pub(crate) fn play_tracks_view(&mut self, tracks: Vec<TrackListRow>, path: &str) {
        let profile = self.data.profile_id().unwrap_or(0);
        let queue: Vec<QueueTrack> = tracks
            .into_iter()
            .map(|t| QueueTrack {
                queue_id: uuid::Uuid::new_v4().to_string(),
                profile_id: profile,
                position: 0,
                path: t.path,
                title: t.title,
                artist: t.artist,
                duration: t.duration,
                cover: t.thumbnail_path,
            })
            .collect();
        self.play_list(queue, path);
    }

    /// L'album de ce morceau en bibliothèque, lancé depuis le début ou
    /// depuis lui ; hors bibliothèque, le morceau seul.
    pub(crate) fn play_album_of(&mut self, path: String, from_start: bool) {
        let app = self.backend.app.clone();
        let paths = vec![path.clone()];
        let groups: std::collections::HashMap<String, Vec<String>> = self.data.versions.song(&path).map(|s| s.files.iter().map(|f| (f.album.clone(), self.data.versions.cards_of(&f.album))).collect()).unwrap_or_default();
        self.backend.call(
            async move {
                let places = library_command::get_track_locations(app.state(), paths).await.unwrap_or_default();
                let Some(place) = places.into_iter().next() else {
                    return Vec::new();
                };
                let Some(album) = place.library_album_id else {
                    return Vec::new();
                };
                let cards = groups.get(&album).cloned().unwrap_or_else(|| vec![album]);
                album_files(&app, place.library_id, cards).await
            },
            move |me, tracks| {
                let tracks = me.data.versions.shown(tracks, Some(&path));
                if tracks.is_empty() {
                    return me.update(Msg::PlayPath(path));
                }
                let start = if from_start { tracks[0].path.clone() } else { path };
                me.play_tracks_view(tracks, &start);
                true
            },
        );
    }

    /// Lance un album de la bibliothèque depuis son premier morceau.
    pub(crate) fn play_album(&mut self, album_id: String) {
        let Some(library) = self.data.library_id else {
            return;
        };
        let app = self.backend.app.clone();
        let cards = self.data.versions.cards_of(&album_id);
        self.backend.call(
            async move { album_files(&app, library, cards).await },
            |me, tracks| {
                let tracks = me.data.versions.shown(tracks, None);
                if let Some(first) = tracks.first().map(|t| t.path.clone()) {
                    me.play_tracks_view(tracks, &first);
                }
                true
            },
        );
    }
}
