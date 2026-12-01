//! Contrôles multimédia du système (panneau de Windows, MPRIS sous Linux, « À l'écoute » de
//! macOS) : activés selon le réglage, tenus au courant du morceau et de l'état de lecture.
//! Leurs touches reviennent par l'événement `smtc-command`.

use crate::app::music_app::MusicApp;
use crate::commands::playback::media_controls_command::{
    disable_media_controls, enable_media_controls, is_media_controls_active, update_media_metadata,
    update_media_playback, MediaMetadataPayload, MediaPlaybackPayload, PlaybackState,
};
use crate::models::app::Status;

impl MusicApp {
    /// Allume ou éteint les contrôles selon le réglage, puis leur envoie le morceau et l'état
    /// s'ils ont changé depuis le dernier envoi.
    pub(crate) fn media_controls_sync(&mut self) {
        let wanted = self.data.flag_default_on("system_media_controls");
        if !wanted {
            if is_media_controls_active() {
                disable_media_controls();
            }
            self.data.player.media_sent = None;
            return;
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
        let id = match &radio {
            Some(m) => Some(format!("radio\u{1f}{}\u{1f}{}", m.title, m.artist.as_deref().unwrap_or_default())),
            None => track.as_ref().map(|t| t.queue_id.clone()),
        };
        let sent = self.data.player.media_sent.clone();
        if sent.as_ref() == Some(&(id.clone(), status)) {
            return;
        }
        if sent.as_ref().map(|s| &s.0) != Some(&id) {
            if let Some(m) = radio {
                update_media_metadata(m);
            } else if let Some(t) = track.as_ref() {
                update_media_metadata(MediaMetadataPayload {
                    title: if t.title.is_empty() { "RustMusic".into() } else { t.title.clone() },
                    artist: t.artist.clone(),
                    album: None,
                    cover_path: t.cover.clone(),
                    duration_secs: t.duration,
                });
            }
        }
        let state = match status {
            Status::Playing => PlaybackState::Playing,
            Status::Paused => PlaybackState::Paused,
            _ => PlaybackState::Stopped,
        };
        let position = self.data.player.position;
        update_media_playback(MediaPlaybackPayload { state, position_secs: (position > 0.).then_some(position) });
        self.data.player.media_sent = Some((id, status));
    }
}
