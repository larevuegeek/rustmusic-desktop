//! Pause prolongée : la sortie exclusive ou DSD est rendue au système, la reprise relance le
//! morceau au même endroit. La sortie partagée se rend elle-même (`shared_engine::pause`).

use karbon_ui::intl::{t, t_with};

use crate::app::music_app::MusicApp;
use crate::app::platform::runtime::spawn_blocking;
use crate::commands::playback::playback;
use crate::core::audio_player::output::shared_engine;
use crate::models::app::Status;
use crate::models::layout::ToastKind;

/// Écart toléré entre la position affichée et celle du moteur ; au-delà, un saut est en attente.
const POSITION_DRIFT: f64 = 1.0;

/// Un avis qui interrompt la lecture reste le temps d'être lu.
const LOST_MS: u64 = 6000;
/// Deux phrases, dont la marche à suivre.
const YIELDED_MS: u64 = 12000;

impl MusicApp {
    /// Le morceau vient d'être mis en pause : la sortie est rendue si la pause dure.
    pub(crate) fn release_output_later(&mut self) {
        let seq = self.data.player.pause_seq;
        self.backend.call(async { tokio::time::sleep(shared_engine::PAUSE_GRACE).await }, move |me, ()| {
            me.release_output(seq);
            false
        });
    }

    fn release_output(&mut self, seq: u64) {
        let player = &mut self.data.player;
        let waiting = player.pause_seq == seq && player.status == Status::Paused && !player.stale_output && player.radio.is_none();
        if !waiting || !shared_engine::release_on_pause() || !playback::holds_output() {
            return;
        }
        player.position = resume_position(player.position, playback::progress().0);
        player.stale_output = true;
        self.backend.fire(async { playback::release_paused() });
    }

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
    /// système. Elle lui est rendue, et la lecture reprend au même endroit en mode partagé (#123).
    pub(crate) fn output_yielded(&mut self, payload: &serde_json::Value) -> bool {
        let Some(card) = payload.as_u64().and_then(|card| u32::try_from(card).ok()) else { return false };
        // Un appareil du réseau vient de prendre le relais : la carte est déjà en train d'être rendue.
        if self.data.network.selected.is_some() {
            return false;
        }
        let device = self.output_name();
        let path = self.data.player.path.clone();
        let position = resume_position(self.data.player.position, playback::progress().0);
        self.data.player.preparing = self.data.player.status == Status::Playing && self.data.player.radio.is_none();
        self.backend.call(async move { spawn_blocking(move || playback::yield_output(card)).await }, move |me, _| {
            // Un autre morceau lancé entre-temps joue déjà en partagé.
            if me.data.player.path == path {
                me.resume_shared(position);
            }
            true
        });
        self.toast_for(ToastKind::Info, t("player.output_yielded"), Some(t_with("player.output_yielded_desc", &[("device", &device)])), YIELDED_MS);
        true
    }

    /// La carte est rendue : ce qui jouait repart, ce qui était en pause repartira à la reprise.
    fn resume_shared(&mut self, position: f64) {
        self.data.player.preparing = false;
        match (self.data.player.status, self.data.player.radio.is_some()) {
            (Status::Playing, true) => self.radio_restart(),
            (Status::Playing, false) => self.restart_current(position),
            (Status::Paused, true) => self.radio_hold(),
            (Status::Paused, false) => self.hold_at(position),
            (Status::Ready | Status::Ended, _) => {}
        }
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

/// La position du moteur est plus fine que celle affichée, sauf si un saut l'attend encore.
fn resume_position(shown: f64, engine: f64) -> f64 {
    if (engine - shown).abs() <= POSITION_DRIFT { engine } else { shown }
}

#[cfg(test)]
mod tests;
