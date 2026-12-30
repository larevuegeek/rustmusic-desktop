//! Moteur de lecture de la 0.6 : karbon-audio, piloté par la file de l'appli.

pub mod airplay;
#[cfg(any(target_os = "linux", test))]
pub mod alsa_cards;
pub mod audio_quality;
mod engine;
mod events;
/// Carte rendue à PipeWire et réservée le temps d'une lecture exclusive ou DSD.
#[cfg(target_os = "linux")]
pub mod linux {
    pub mod device_reservation;
    pub mod output;
    pub mod pipewire_profile;
    pub mod profile_watch;
}
pub mod outputs;
pub mod pipeline;
pub mod replay_gain;
pub mod settings;

use std::sync::OnceLock;

pub use engine::{Backend, Engine};
pub use settings::EngineSettings;

use crate::app::AppHandle;

static ENGINE: OnceLock<Engine> = OnceLock::new();

/// Au lancement : le moteur de l'appli (le lecteur s'ouvre à la première lecture).
pub fn init(app: AppHandle, settings: EngineSettings) {
    let backend = Backend { sources: Some(crate::core::track_sources::provider()), ..Backend::default() };
    if ENGINE.set(Engine::new(app, backend, settings)).is_err() {
        log::warn!("Moteur de lecture déjà prêt");
    }
}

pub fn engine() -> Option<&'static Engine> {
    ENGINE.get()
}

/// Change un réglage du moteur ; sans moteur (essais), rien.
pub fn update(change: impl FnOnce(&mut EngineSettings)) {
    if let Some(engine) = engine() {
        engine.update(change);
    }
}

/// Joue sur l'appareil AirPlay `device`, ou sur la carte son (`None`) ; rend la main une
/// fois l'ancienne sortie fermée et le nouveau lecteur prêt.
pub fn set_airplay(device: Option<airplay::AirplayChoice>) {
    let Some(engine) = engine() else { return };
    if let Some(rebuild) = engine.update(|s| s.airplay = device) {
        let _ = rebuild.join();
    }
}

/// Lecture sans blanc voulue (activée par défaut).
pub fn gapless_enabled() -> bool {
    engine().is_none_or(Engine::gapless)
}
