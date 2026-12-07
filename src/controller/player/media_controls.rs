//! Contrôles multimédia du système (panneau de Windows, MPRIS sous Linux, « À l'écoute » de
//! macOS) : activés selon le réglage, tenus au courant du morceau et de l'état de lecture.
//! Leurs touches reviennent par l'événement `smtc-command`.

use crate::app::music_app::MusicApp;
use crate::commands::playback::media_controls_command::{
    disable_media_controls, enable_media_controls, is_media_controls_active, update_media_metadata,
    update_media_playback, MediaMetadataPayload, MediaPlaybackPayload, PlaybackState,
};
use crate::models::app::Status;
use std::time::{Duration, Instant};

/// Écart (s) entre la position réelle et celle que le système en déduit, au-delà duquel elle
/// est renvoyée (déplacement dans le morceau).
const DRIFT: f64 = 1.5;
/// MPRIS ne fait pas avancer la position tout seul : elle est renvoyée à ce rythme pendant la
/// lecture, pour les clients qui l'interrogent (Music Presence, widgets).
const MPRIS_REFRESH: Duration = Duration::from_secs(1);

impl MusicApp {
    /// Allume ou éteint les contrôles selon le réglage, puis leur envoie le morceau et l'état
    /// s'ils ont changé depuis le dernier envoi.
    /// Plus rien de chargé : les contrôles du système se ferment.
    pub(crate) fn media_controls_clear(&mut self) {
        if is_media_controls_active() {
            disable_media_controls();
        }
        self.data.player.media_sent = None;
    }

    pub(crate) fn media_controls_sync(&mut self) {
        let wanted = self.data.flag_default_on("system_media_controls");
        if !wanted {
            return self.media_controls_clear();
        }
        if self.data.player.media_unavailable {
            return;
        }
        // Windows : la fenêtre n'est pas encore affichée (démarrage, aperçu) ; nouvel essai au
        // prochain envoi, sans déclarer les contrôles indisponibles.
        if cfg!(target_os = "windows") && !is_media_controls_active() && crate::app::platform::native_window::main().is_none() {
            return;
        }
        if !is_media_controls_active() {
            if let Err(e) = enable_media_controls(self.backend.app.clone()) {
                log::warn!("🎛️  Contrôles multimédia du système indisponibles : {e}");
                self.data.player.media_unavailable = true;
                return;
            }
            self.data.player.media_sent = None;
        }

        // Radio : la station et le titre annoncé, à la place du morceau de la file.
        let radio = self.data.player.radio.as_ref().map(|r| MediaMetadataPayload {
            title: r.station.name.clone(),
            artist: r.title.clone(),
            album: None,
            cover_path: r.logo.clone(),
            duration_secs: None,
        });
        let track = self.data.current_track().cloned();
        let status = self.data.player.status;
        // L'album vient des tags du fichier chargé, lus après le début du morceau : son
        // arrivée renvoie les métadonnées.
        let album = track
            .as_ref()
            .filter(|t| self.data.player.path.as_deref() == Some(t.path.as_str()))
            .and_then(|_| self.data.player.audio.as_ref())
            .and_then(|a| a.tags.album.clone())
            .unwrap_or_default();
        let id = match &radio {
            Some(m) => Some(format!("radio\u{1f}{}\u{1f}{}", m.title, m.artist.as_deref().unwrap_or_default())),
            None => track.as_ref().map(|t| format!("{}\u{1f}{album}", t.queue_id)),
        };
        let sent = self.data.player.media_sent.clone();
        if sent.as_ref() == Some(&(id.clone(), status)) {
            if self.media_position_stale() {
                self.media_send_playback();
            }
            return;
        }
        if sent.as_ref().map(|s| &s.0) != Some(&id) {
            if let Some(m) = radio {
                update_media_metadata(m);
            } else if let Some(t) = track.as_ref() {
                update_media_metadata(MediaMetadataPayload {
                    title: if t.title.is_empty() { "RustMusic".into() } else { t.title.clone() },
                    artist: t.artist.clone(),
                    album: Some(album),
                    cover_path: t.cover.clone(),
                    duration_secs: t.duration,
                });
            }
        }
        self.media_send_playback();
        self.data.player.media_sent = Some((id, status));
    }

    /// Envoie l'état et la position de lecture.
    fn media_send_playback(&mut self) {
        let state = match self.data.player.status {
            Status::Playing => PlaybackState::Playing,
            Status::Paused => PlaybackState::Paused,
            _ => PlaybackState::Stopped,
        };
        let position = self.data.player.position;
        update_media_playback(MediaPlaybackPayload { state, position_secs: Some(position.max(0.)) });
        self.data.player.media_position = Some((position, Instant::now()));
    }

    /// La position connue du système n'est plus la bonne : déplacement dans le morceau, ou
    /// MPRIS à rafraîchir.
    fn media_position_stale(&self) -> bool {
        let Some((sent, at)) = self.data.player.media_position else { return true };
        let playing = self.data.player.status == Status::Playing && self.data.player.radio.is_none();
        let elapsed = at.elapsed();
        let expected = if playing { sent + elapsed.as_secs_f64() } else { sent };
        let mpris = cfg!(target_os = "linux") && playing && elapsed >= MPRIS_REFRESH;
        (self.data.player.position - expected).abs() > DRIFT || (!playing && (self.data.player.position - sent).abs() > 0.5) || mpris
    }
}
