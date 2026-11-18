//! Tauri commands for the audio quality profile (settings UI).
//!
//! Persists the user's choice in the `settings` table under
//! `audio_quality_profile` (`"auto" | "high" | "medium" | "low"`), and keeps
//! the in-memory resolved profile up to date so player threads pick changes
//! up on the next track.

use serde::Serialize;
use std::path::PathBuf;
use std::sync::Mutex;
use crate::app::State;

use crate::commands::playback::playback;
use crate::core::audio_player::replay_gain::{self, ReplayGainMode};
use crate::core::audio_player::audio_quality::{
    self, AudioQualityProfile, AudioQualitySetting,
};
use crate::core::system::detect;
use crate::repository::settings::settings_repository::SettingsRepository;
use crate::app::platform::app_state::AppState;
use crate::helper::error::app_error::AppError;

const KEY: &str = "audio_quality_profile";
const RG_MODE_KEY: &str = "replay_gain_mode";
const RG_PREAMP_KEY: &str = "replay_gain_preamp";
const GAPLESS_KEY: &str = "gapless";

// La préparation attend le réseau : une ancienne demande ne doit pas remplacer
// une suite plus récente. Le verrou sérialise l'invalidation et la publication.
static NEXT_REQUEST: Mutex<u64> = Mutex::new(0);

#[cfg(test)]
mod gapless_tests;

/// Status payload returned to the frontend. Bundles everything the UI needs
/// in one round-trip.
#[derive(Debug, Serialize)]
pub struct AudioQualityStatus {
    /// User-chosen setting (auto / high / medium / low).
    pub setting: AudioQualitySetting,
    /// Concrete profile currently driving the pipeline.
    pub resolved: AudioQualityProfile,
    /// `Some("kvm" | "vmware" | ...)` when the host is virtualised; `None` on bare metal.
    pub virt_kind: Option<String>,
    /// Logical core count detected on the host.
    pub cpu_cores: usize,
}

fn detect_virt_kind() -> Option<String> {
    #[cfg(target_os = "linux")]
    {
        return crate::core::system::detect::detect_linux_virt();
    }
    #[cfg(not(target_os = "linux"))]
    {
        None
    }
}

/// Read the persisted setting, resolve it, and apply it to the global
/// in-memory profile. Called once at app boot from `run()`.
pub async fn init_from_settings(state: &AppState) {
    let raw = SettingsRepository::get(&state.pool, KEY)
        .await
        .ok()
        .flatten();
    let setting = AudioQualitySetting::parse_or_auto(raw.as_deref());
    let resolved = setting.resolve();
    audio_quality::set_current_profile(resolved);
    log::info!(
        "🎚  Audio quality : setting={:?}, resolved={:?}",
        setting, resolved
    );

    // Replay Gain : les threads audio lisent des atomics, il faut donc pousser
    // les valeurs persistées AVANT la première lecture.
    let (mode, preamp) = read_replay_gain(state).await;
    replay_gain::set_mode(mode);
    replay_gain::set_preamp_db(preamp);
    log::info!(
        "🔊 Replay Gain : mode={:?}, préampli={:+.1} dB",
        mode, preamp
    );

    // Lecture sans blanc : activée par défaut (absence de clé = activé).
    let gapless = SettingsRepository::get(&state.pool, GAPLESS_KEY)
        .await
        .ok()
        .flatten()
        .map(|v| v != "false")
        .unwrap_or(true);
    crate::core::audio_player::preload::set_gapless_enabled(gapless);
}

/// Annonce la piste qui suivra, pour permettre son préchargement.
///
/// Appelée par le frontend chaque fois que « la suite » change : nouvelle
/// lecture, réordonnancement, shuffle, repeat, ajout ou retrait. `None`
/// signifie « rien après » (fin de file, minuterie de fin de morceau).
pub async fn set_next_track(state: crate::app::State<'_, AppState>, path: Option<String>) -> Result<(), AppError> {
    prepare_next_track(&state.pool, path.map(PathBuf::from)).await
}

async fn prepare_next_track(pool: &sqlx::SqlitePool, path: Option<PathBuf>) -> Result<(), AppError> {
    let target = playback::target();
    let request = {
        let mut current = NEXT_REQUEST.lock().unwrap_or_else(|e| e.into_inner());
        *current = current.wrapping_add(1);
        // Avant le premier await : play_file peut déjà démarrer et annuler les
        // autres téléchargements, mais il doit garder celui de cette piste.
        crate::core::subsonic::stream::protect_next(path.clone());
        // La précédente réserve locale n'est plus valable pendant cette préparation.
        // UPnP gère sa suite dans une tâche : ne lui envoyer qu'une seule mise à
        // jour finale, pour qu'un effacement retardé ne supprime pas la nouvelle.
        if target == playback::Target::Local {
            playback::set_next(None);
        }
        *current
    };

    // Le décodeur doit trouver un fichier lisible, pas un téléchargement dont
    // le .part n'existe pas encore. Le reste continue d'arriver pendant le décodage.
    let result = if let Some(p) = &path {
        use crate::service::external_server::track_service::{prepare, Wait};
        prepare(
            pool,
            p,
            if target == playback::Target::Upnp {
                Wait::Whole
            } else {
                Wait::Start
            },
        )
        .await
    } else {
        Ok(())
    };
    let current = NEXT_REQUEST.lock().unwrap_or_else(|e| e.into_inner());
    if *current != request || playback::target() != target {
        return Ok(());
    }
    if let Err(e) = result {
        playback::set_next(None);
        log::warn!("☁️  Morceau suivant indisponible : {e}");
        return Ok(());
    }
    playback::set_next(path);
    Ok(())
}

/// Synchronise la préférence « lecture sans blanc » vers l'atomique lu par les
/// threads audio. La persistance est assurée par le store côté frontend
/// (clé `gapless`), comme pour la sortie exclusive.
pub fn log_player_event(message: String) {
    // Incidents du lecteur vus par l'interface : sans ça, absents du journal.
    log::warn!("🎛  Interface : {message}");
}

pub fn set_gapless(enabled: bool) {
    crate::core::audio_player::preload::set_gapless_enabled(enabled);
}

/// Lit les réglages Replay Gain persistés (valeurs par défaut si absents).
async fn read_replay_gain(state: &AppState) -> (ReplayGainMode, f32) {
    let raw_mode = SettingsRepository::get(&state.pool, RG_MODE_KEY)
        .await
        .ok()
        .flatten();
    let raw_preamp = SettingsRepository::get(&state.pool, RG_PREAMP_KEY)
        .await
        .ok()
        .flatten();
    (
        ReplayGainMode::parse_or_off(raw_mode.as_deref()),
        raw_preamp
            .and_then(|v| v.parse::<f32>().ok())
            .filter(|v| v.is_finite())
            .unwrap_or(0.0),
    )
}

/// Réglages Replay Gain exposés à l'UI.
#[derive(Debug, Serialize)]
pub struct ReplayGainSettings {
    /// `"off" | "track" | "album"`.
    pub mode: String,
    /// Pré-ampli en dB, borné à ±15.
    pub preamp_db: f32,
}

pub async fn get_replay_gain_settings(
    state: State<'_, AppState>,
) -> Result<ReplayGainSettings, AppError> {
    let (mode, preamp) = read_replay_gain(&state).await;
    Ok(ReplayGainSettings {
        mode: mode.as_str().to_string(),
        preamp_db: preamp,
    })
}

/// Applique et persiste les réglages. Le morceau en cours suit aussitôt : on
/// règle le préampli en écoutant.
pub async fn set_replay_gain_settings(
    state: State<'_, AppState>,
    mode: String,
    preamp_db: f32,
) -> Result<ReplayGainSettings, AppError> {
    let parsed = ReplayGainMode::parse_or_off(Some(&mode));
    let preamp = if preamp_db.is_finite() {
        preamp_db.clamp(-15.0, 15.0)
    } else {
        0.0
    };

    SettingsRepository::set(&state.pool, RG_MODE_KEY, parsed.as_str())
        .await
        .map_err(AppError::from)?;
    SettingsRepository::set(&state.pool, RG_PREAMP_KEY, &preamp.to_string())
        .await
        .map_err(AppError::from)?;

    replay_gain::set_mode(parsed);
    replay_gain::set_preamp_db(preamp);
    replay_gain::refresh_current();
    log::info!(
        "🔊 Replay Gain updated : mode={:?}, préampli={:+.1} dB",
        parsed, preamp
    );

    Ok(ReplayGainSettings {
        mode: parsed.as_str().to_string(),
        preamp_db: preamp,
    })
}

pub async fn get_audio_quality_status(
    state: State<'_, AppState>,
) -> Result<AudioQualityStatus, AppError> {
    let raw = SettingsRepository::get(&state.pool, KEY)
        .await
        .map_err(AppError::from)?;
    let setting = AudioQualitySetting::parse_or_auto(raw.as_deref());
    let resolved = setting.resolve();
    Ok(AudioQualityStatus {
        setting,
        resolved,
        virt_kind: detect_virt_kind(),
        cpu_cores: detect::logical_cpu_count(),
    })
}

pub async fn set_audio_quality_setting(
    state: State<'_, AppState>,
    value: String,
) -> Result<AudioQualityStatus, AppError> {
    let setting = AudioQualitySetting::parse_or_auto(Some(&value));
    SettingsRepository::set(&state.pool, KEY, setting.as_str())
        .await
        .map_err(AppError::from)?;

    let resolved = setting.resolve();
    audio_quality::set_current_profile(resolved);
    log::info!(
        "🎚  Audio quality updated : setting={:?}, resolved={:?}",
        setting, resolved
    );

    Ok(AudioQualityStatus {
        setting,
        resolved,
        virt_kind: detect_virt_kind(),
        cpu_cores: detect::logical_cpu_count(),
    })
}
