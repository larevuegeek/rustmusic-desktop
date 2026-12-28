//! Aiguillage de la lecture : le lecteur de RustMusic (carte son ou AirPlay) ou un
//! lecteur réseau UPnP qui lit lui-même les fichiers. Chaque action traite les deux
//! cas par un `match` : une nouvelle cible ne compile pas tant qu'elle n'est pas gérée.

use std::path::PathBuf;

use crate::app::AppHandle;

use crate::core::network_player::session;
use crate::core::player_engine::{self, Engine};
use crate::core::settings_manager::settings_manager::SettingsManager;
use crate::models::player::LoopRange;

/// Qui joue.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Target {
    /// Le lecteur de RustMusic ; AirPlay n'en est qu'une sortie.
    Local,
    /// Un lecteur UPnP/DLNA choisi comme sortie.
    Upnp,
}

pub fn target() -> Target {
    if session::is_active() { Target::Upnp } else { Target::Local }
}

/// Le moteur karbon-audio, s'il est prêt.
fn engine() -> Option<&'static Engine> {
    let engine = player_engine::engine();
    if engine.is_none() {
        log::error!("⚠️ Moteur de lecture non initialisé !");
    }
    engine
}

/// Lance `path` ; sur le lecteur local, un morceau en cours bascule lecture/pause et `start`
/// est la position de départ en secondes.
pub async fn play(app: AppHandle, path: PathBuf, start: Option<f64>) {
    // Une seule source : un morceau ou un épisode coupe la radio.
    if !crate::core::radio::live::is_live_path(&path) {
        crate::core::radio::live::stop();
    }
    match target() {
        Target::Upnp => {
            // Une seule sortie joue : le lecteur local se tait.
            stop_local();
            if let Err(e) = session::play(app.clone(), path).await {
                log::error!("📡 Lecture réseau impossible : {e}");
                let _ = app.emit("network-player-error", e);
            }
        }
        Target::Local => {
            let Some(engine) = engine() else { return };
            if engine.is_active() {
                if engine.is_paused() { engine.resume() } else { engine.pause() }
                return;
            }
            // Une lecture depuis une position attend que le morceau précédent se taise.
            let engine = engine.clone();
            let _ = tokio::task::spawn_blocking(move || engine.play(path, start)).await;
        }
    }
}

pub async fn toggle_pause() {
    match target() {
        Target::Upnp => {
            if let Err(e) = session::toggle_pause().await {
                log::warn!("📡 Pause réseau : {e}");
            }
        }
        Target::Local => {
            let Some(engine) = engine() else { return };
            if engine.is_paused() { engine.resume() } else { engine.pause() }
            // Radio : la pause fait le différé.
            crate::core::radio::live::set_paused(engine.is_paused());
        }
    }
}

pub async fn stop() {
    // La radio d'abord : son lecteur attend peut-être des données, il doit lâcher tout de suite.
    crate::core::radio::live::stop();
    match target() {
        Target::Upnp => {
            if let Err(e) = session::stop().await {
                log::debug!("📡 Arrêt réseau : {e}");
            }
        }
        Target::Local => stop_local(),
    }
}

/// Arrête le lecteur local seulement (une sortie réseau prend le relais).
pub fn stop_local() {
    if let Some(engine) = player_engine::engine() {
        engine.stop();
    }
}

/// Arrête le lecteur local et rend sa sortie au système.
pub fn release_local() {
    if let Some(engine) = player_engine::engine() {
        engine.stop_and_release();
    }
}

/// Arrête ce qui joue, avant de changer de sortie.
pub async fn stop_all() {
    release_local();
    match target() {
        Target::Upnp => {
            let _ = session::stop().await;
        }
        Target::Local => {}
    }
}

/// (position, durée) en secondes.
pub fn progress() -> (f64, f64) {
    match target() {
        Target::Upnp => session::progress(),
        // AirPlay compris : karbon-audio donne la position entendue (~2 s après l'envoi).
        Target::Local => player_engine::engine().map_or((0.0, 0.0), Engine::progress),
    }
}

pub async fn seek(position: f64) {
    match target() {
        Target::Upnp => {
            if let Err(e) = session::seek(position).await {
                log::warn!("📡 Seek réseau : {e}");
            }
        }
        Target::Local => {
            if let Some(engine) = engine() {
                engine.seek(position);
            }
        }
    }
}

/// Volume 0–100 ; celui du lecteur local est aussi mémorisé pour le prochain lancement.
pub async fn set_volume(volume: u8) {
    let volume = volume.min(100);
    match target() {
        // Lecteur réseau : son volume à lui ; celui du lecteur local reste tel quel.
        Target::Upnp => {
            if let Err(e) = session::set_volume(volume).await {
                log::warn!("📡 Volume réseau : {e}");
            }
        }
        Target::Local => {
            player_engine::update(|s| s.volume = volume);
            if let Ok(mut config) = SettingsManager::load_config() {
                config.volume_initial = volume;
                let _ = SettingsManager::save_config(&config);
            }
        }
    }
}

/// Volume affiché ; sans réponse du lecteur réseau, celui du lecteur local.
pub async fn volume() -> u8 {
    let remote = match target() {
        Target::Upnp => session::volume().await,
        Target::Local => None,
    };
    remote
        .or_else(|| player_engine::engine().map(Engine::volume))
        .or_else(|| SettingsManager::load_config().ok().map(|c| c.volume_initial))
        .unwrap_or(80)
}

/// Piste qui suivra (`None` : rien après), pour l'enchaînement sans blanc.
pub fn set_next(path: Option<PathBuf>) {
    match target() {
        Target::Upnp => {
            crate::app::platform::runtime::spawn(session::set_next(path));
        }
        Target::Local => {
            if let Some(engine) = player_engine::engine() {
                engine.set_next(path);
            }
        }
    }
}

/// Boucle A-B du titre `range.path` (`None` : aucune) : à B, la lecture reprend à A sans rien
/// annoncer. Sans attente. Un lecteur UPnP joue lui-même : sans effet sur lui.
pub fn set_loop(range: Option<LoopRange>) {
    if let Some(engine) = player_engine::engine() {
        engine.set_loop(range);
    }
}

/// Vitesse de lecture (épisodes), entendue tout de suite ; aussi en exclusif, jamais en DSD.
pub fn set_speed(speed: f32) {
    if let Some(engine) = player_engine::engine() {
        engine.set_speed(speed);
    }
}

/// Vitesse en cours, bornée.
pub fn speed() -> f32 {
    player_engine::engine().map_or(1.0, Engine::speed)
}
