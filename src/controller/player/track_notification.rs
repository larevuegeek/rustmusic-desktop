//! Réglages › Général › Notifications : un nouveau morceau lancé s'annonce sur le bureau.

use crate::app::music_app::MusicApp;
use crate::core::system::desktop_notification::{self, Notice};
use crate::models::app::Status;

impl MusicApp {
    /// Annonce le morceau de la file qui vient de démarrer (une fois par morceau).
    pub(crate) fn track_notification_sync(&mut self) {
        if self.data.player.status != Status::Playing || self.data.player.radio.is_some() {
            return;
        }
        let Some(track) = self.data.current_track().cloned() else { return };
        if self.data.player.notified.as_deref() == Some(track.queue_id.as_str()) {
            return;
        }
        self.data.player.notified = Some(track.queue_id.clone());
        if !self.data.flag("show_notifications") {
            return;
        }
        let title = if track.title.is_empty() { "RustMusic".to_string() } else { track.title.clone() };
        let body = track.artist.clone().unwrap_or_default();
        let cover = track.cover.clone().filter(|c| !c.is_empty() && !c.starts_with("http"));
        self.backend.fire(async move {
            // La miniature 2x suffit à l'icône d'une notification.
            let image = cover.and_then(|c| crate::helper::library::thumbnail_helper::resolve_thumbnail(&c.replace("\\full\\", "\\2x\\").replace("/full/", "/2x/")));
            desktop_notification::show(Notice { title, body, image }).await;
        });
    }
}
