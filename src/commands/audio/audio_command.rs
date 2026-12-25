//! Tauri commands for the audio quality profile (settings UI).
//!
//! Persists the user's choice in the `settings` table under
//! `audio_quality_profile` (`"auto" | "high" | "medium" | "low"`), and keeps
//! the in-memory resolved profile up to date so player threads pick changes
//! up on the next track.

use std::path::PathBuf;
use std::sync::Mutex;

use serde::Serialize;
use crate::app::State;

use crate::core::player_engine::audio_quality::{AudioQualityProfile, AudioQualitySetting};
use crate::core::player_engine::replay_gain::ReplayGainMode;
use crate::core::system::detect;
use crate::repository::settings::settings_repository::SettingsRepository;
use crate::app::platform::app_state::AppState;
use crate::helper::error::app_error::AppError;

const KEY: &str = "audio_quality_profile";
const RG_MODE_KEY: &str = "replay_gain_mode";
const RG_PREAMP_KEY: &str = "replay_gain_preamp";
const GAPLESS_KEY: &str = "gapless";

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
    crate::core::player_engine::update(|s| s.profile = resolved);
    log::info!(
        "🎚  Audio quality : setting={:?}, resolved={:?}",
        setting, resolved
    );

    // Replay Gain : le moteur l'a avant la première lecture.
    let (mode, preamp) = read_replay_gain(state).await;
    crate::core::player_engine::update(|s| {
        s.replay_gain = mode;
        s.preamp_db = preamp;
    });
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
    set_gapless(gapless);
}

/// Demandes de morceau suivant, numérotées : seule la dernière s'applique.
pub struct NextRequests(Mutex<(u64, Option<PathBuf>)>);

impl NextRequests {
    pub const fn new() -> Self {
        Self(Mutex::new((0, None)))
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, (u64, Option<PathBuf>)> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Nouvelle demande : son numéro ; son morceau devient aussitôt le suivant voulu.
    pub fn begin(&self, path: Option<PathBuf>) -> u64 {
        let mut last = self.lock();
        last.0 += 1;
        last.1 = path;
        last.0
    }

    /// Applique `apply` si `request` est toujours la dernière (sous le verrou : rien ne passe entre les deux).
    pub fn finish(&self, request: u64, apply: impl FnOnce()) -> bool {
        let last = self.lock();
        if last.0 != request {
            return false;
        }
        apply();
        true
    }

    /// Morceau suivant de la dernière demande.
    pub fn wanted(&self) -> Option<PathBuf> {
        self.lock().1.clone()
    }
}

static NEXT: NextRequests = NextRequests::new();

/// Le morceau suivant demandé en dernier : son téléchargement est épargné au lancement d'un morceau.
pub fn wanted_next() -> Option<PathBuf> {
    NEXT.wanted()
}

/// Annonce la piste qui suivra, pour permettre son préchargement.
///
/// Appelée par le frontend chaque fois que « la suite » change : nouvelle
/// lecture, réordonnancement, shuffle, repeat, ajout ou retrait. `None`
/// signifie « rien après » (fin de file, minuterie de fin de morceau).
pub async fn set_next_track(state: crate::app::State<'_, AppState>, path: Option<String>) -> Result<(), AppError> {
    let path = path.map(PathBuf::from);
    // Numéro pris avant l'attente : une préparation lente ne remplace pas une demande plus récente.
    let request = NEXT.begin(path.clone());
    // Suivant distant : son téléchargement commence dès maintenant, l'enchaînement le trouvera prêt.
    // Un lecteur réseau, lui, le reçoit entier.
    if let Some(p) = &path {
        if let Err(e) = crate::service::library::cue_tracks::prepare(&state.pool, p).await {
            log::warn!("💿 Piste CUE suivante illisible : {e}");
        }
        use crate::service::external_server::track_service::{prepare, Wait};
        let upnp = crate::commands::playback::playback::target() == crate::commands::playback::playback::Target::Upnp;
        if let Err(e) = prepare(&state.pool, p, if upnp { Wait::Whole } else { Wait::Nothing }).await {
            log::warn!("☁️  Morceau suivant indisponible : {e}");
        }
    }
    if !NEXT.finish(request, || crate::commands::playback::playback::set_next(path)) {
        log::debug!("⏭  Morceau suivant dépassé par une demande plus récente");
    }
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
    crate::core::player_engine::update(|s| s.gapless = enabled);
}

/// « Libérer la carte son en pause » : karbon-audio rend la sortie après 15 s de pause.
pub fn set_release_on_pause(enabled: bool) {
    crate::core::player_engine::update(|s| s.release_on_pause = enabled);
}

/// « DSD multicanal » : `stereo_dsd` (le DAC reste en DSD) ou `pcm` ; le lecteur est recréé.
pub fn set_multichannel_dsd(value: Option<&str>) {
    let mode = crate::core::player_engine::settings::multichannel_dsd_from(value);
    crate::core::player_engine::update(|s| s.multichannel_dsd = mode);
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

    // Le morceau en cours suit aussitôt (karbon-audio le reprend à la position entendue).
    crate::core::player_engine::update(|s| {
        s.replay_gain = parsed;
        s.preamp_db = preamp;
    });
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
    crate::core::player_engine::update(|s| s.profile = resolved);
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

#[cfg(test)]
mod tests;
