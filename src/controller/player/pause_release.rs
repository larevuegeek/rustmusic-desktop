//! Sortie qui ne répond plus : la reprise après une pause qui n'a pas pu rouvrir la sortie,
//! et la sortie perdue en pleine lecture. La pause prolongée rend la sortie dans karbon-audio
//! (`release_after_pause`).

use karbon_ui::intl::{t, t_with};

use crate::app::music_app::MusicApp;
use crate::commands::playback::playback;
use crate::models::app::Status;
use crate::models::layout::ToastKind;

/// Un avis qui interrompt la lecture reste le temps d'être lu.
const LOST_MS: u64 = 6000;
/// Deux phrases, dont la marche à suivre.
const YIELDED_MS: u64 = 12000;

impl MusicApp {
    /// `playback-failed` : la reprise n'a pas pu rouvrir la sortie. Le morceau reste en pause à sa place.
    pub(crate) fn resume_failed(&mut self, path: &str) -> bool {
        if self.data.player.path.as_deref() != Some(path) {
            return false;
        }
        let Some(position) = self.data.player.resuming_at.take() else {
            return false;
        };
        self.hold_at(position);
        let name = self.output_name();
        self.toast_for(ToastKind::Error, t("player.output_lost"), Some(t_with("player.output_stopped", &[("lost", &name)])), LOST_MS);
        true
    }

    /// `audio-output-lost` : la sortie partagée a disparu ; une autre a pris le relais, ou rien.
    pub(crate) fn output_lost(&mut self, payload: &serde_json::Value) -> bool {
        let lost = payload["device"].as_str().unwrap_or_default();
        if let Some(device) = payload["fallback"].as_str() {
            let text = t_with("player.output_fallback", &[("lost", lost), ("device", device)]);
            self.toast_for(ToastKind::Warning, t("player.output_lost"), Some(text), LOST_MS);
            return true;
        }
        if self.data.player.radio.is_some() {
            self.radio_hold();
        } else if self.data.player.path.is_some() {
            self.hold_at(self.data.player.position);
            self.backend.fire(async { playback::stop_local() });
        }
        self.toast_for(ToastKind::Error, t("player.output_lost"), Some(t_with("player.output_stopped", &[("lost", lost)])), LOST_MS);
        true
    }

    /// `audio-output-yielded` : la sortie tenue en exclusif a été choisie dans les réglages du
    /// système. Le moteur la lui rend et reprend au même endroit en mode partagé (#123).
    pub(crate) fn output_yielded(&mut self) -> bool {
        let device = self.output_name();
        self.toast_for(ToastKind::Info, t("player.output_yielded"), Some(t_with("player.output_yielded_desc", &[("device", &device)])), YIELDED_MS);
        true
    }

    /// En pause à `position` ; la reprise relancera le morceau.
    fn hold_at(&mut self, position: f64) {
        self.data.player.preparing = false;
        self.data.player.position = position;
        self.data.player.stale_output = true;
        self.data.player.pause_seq += 1;
        self.set_status(Status::Paused);
    }

    fn output_name(&self) -> String {
        let name = self.data.player.pipeline.as_ref().and_then(|p| p["device_name"].as_str());
        name.map_or_else(|| t("player.output_default"), String::from)
    }
}
