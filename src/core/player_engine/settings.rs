//! Réglages du moteur, tels que l'appli les connaît, et leur traduction en options karbon-audio.

use std::time::Duration;

use karbon_audio::player::{DsdOutput, KeepOutput, MultichannelDsd, PlayerOptions, QualityProfile, ReplayGainMode, ReplayGainSettings};

use super::airplay::AirplayChoice;
use super::audio_quality::AudioQualityProfile;
use super::replay_gain::ReplayGainMode as AppReplayGain;

/// Pause plus longue : la sortie est rendue au système (« Libérer la carte son en pause », #107).
pub const RELEASE_AFTER_PAUSE: Duration = Duration::from_secs(15);
/// Réserve en DSD : un disque ou un iCloud lent ne fait pas décrocher le DAC (0.5.11).
pub const DSD_BUFFER_SECONDS: f32 = 20.0;

#[derive(Debug, Clone, PartialEq)]
pub struct EngineSettings {
    /// Nom de la sortie choisie (`device_default`) ; `None` : celle du système.
    pub device: Option<String>,
    pub exclusive: bool,
    /// « DSD natif (DoP) » ; sinon le DSD est converti en PCM.
    pub dsd_native: bool,
    /// Linux : la sortie que nous tenions a été choisie dans le système, qui l'a reprise (#123).
    /// Lecture partagée jusqu'à ce que la sortie ou le mode exclusif soit choisi de nouveau ici.
    pub output_yielded: bool,
    pub release_on_pause: bool,
    pub profile: AudioQualityProfile,
    pub multichannel_dsd: MultichannelDsd,
    /// 0 à 100, comme le curseur.
    pub volume: u8,
    pub replay_gain: AppReplayGain,
    pub preamp_db: f32,
    pub gapless: bool,
    /// Appareil AirPlay choisi comme sortie ; `None` : la carte son.
    pub airplay: Option<AirplayChoice>,
}

impl Default for EngineSettings {
    fn default() -> Self {
        Self {
            device: None,
            exclusive: false,
            dsd_native: false,
            output_yielded: false,
            release_on_pause: false,
            profile: AudioQualityProfile::Medium,
            multichannel_dsd: MultichannelDsd::StereoDsd,
            volume: 80,
            replay_gain: AppReplayGain::Off,
            preamp_db: 0.0,
            gapless: true,
            airplay: None,
        }
    }
}

/// Ce que karbon-audio ne change pas à chaud : le lecteur est recréé.
#[derive(Debug, Clone, PartialEq)]
pub struct OutputKey {
    device: Option<String>,
    exclusive: bool,
    dsd_native: bool,
    release_on_pause: bool,
    profile: AudioQualityProfile,
    multichannel_dsd: MultichannelDsd,
    airplay: Option<AirplayChoice>,
}

impl EngineSettings {
    pub fn output_key(&self) -> OutputKey {
        OutputKey {
            device: self.device.clone(),
            exclusive: self.direct(self.exclusive),
            dsd_native: self.direct(self.dsd_native),
            release_on_pause: self.release_on_pause,
            profile: self.profile,
            multichannel_dsd: self.multichannel_dsd,
            airplay: self.airplay.clone(),
        }
    }

    /// `wanted`, sauf si la carte a été cédée au système.
    fn direct(&self, wanted: bool) -> bool {
        wanted && !self.output_yielded
    }

    pub fn replay_gain_settings(&self) -> ReplayGainSettings {
        ReplayGainSettings { mode: replay_gain_mode(self.replay_gain), preamp_db: self.preamp_db, fallback_db: 0.0, prevent_clipping: true }
    }

    /// Options du lecteur ; `device_id` : la sortie telle que karbon-audio la désigne.
    pub fn player_options(&self, device_id: Option<String>, speed: f32) -> PlayerOptions {
        let mut options = PlayerOptions::for_profile(quality_profile(self.profile));
        options.output.device_id = device_id;
        options.output.exclusive = self.direct(self.exclusive);
        options.dsd_buffer_seconds = DSD_BUFFER_SECONDS;
        options.dsd_output = if self.direct(self.dsd_native) { DsdOutput::Native } else { DsdOutput::Pcm };
        options.multichannel_dsd = self.multichannel_dsd;
        options.release_after_pause = self.release_on_pause.then_some(RELEASE_AFTER_PAUSE);
        options.keep_output_after_stop = KeepOutput::default();
        // NAS : un fichier tenu ouvert ne peut pas recevoir de nouveaux tags (Windows).
        options.load_network_files = true;
        options.volume = volume_gain(self.volume);
        options.replay_gain = self.replay_gain_settings();
        options.speed = speed;
        // AirPlay : 16 bits 44,1 kHz stéréo, sans exclusif ; le DSD y est converti exprès.
        if self.airplay.is_some() {
            options.output.exclusive = false;
            options.dsd_output = DsdOutput::Pcm;
        }
        options
    }
}

/// Réglage « DSD multicanal » (`multichannel_dsd`) : `stereo_dsd` (par défaut) ou `pcm`.
pub fn multichannel_dsd_from(value: Option<&str>) -> MultichannelDsd {
    match value {
        Some("pcm") => MultichannelDsd::Pcm,
        _ => MultichannelDsd::StereoDsd,
    }
}

pub fn multichannel_dsd_value(mode: MultichannelDsd) -> &'static str {
    match mode {
        MultichannelDsd::Pcm => "pcm",
        MultichannelDsd::StereoDsd => "stereo_dsd",
    }
}

/// Volume de la 0.5 : linéaire, 100 laisse les échantillons intacts.
pub fn volume_gain(volume: u8) -> f32 {
    f32::from(volume.min(100)) / 100.0
}

pub fn quality_profile(profile: AudioQualityProfile) -> QualityProfile {
    match profile {
        AudioQualityProfile::High => QualityProfile::High,
        AudioQualityProfile::Medium => QualityProfile::Medium,
        AudioQualityProfile::Low => QualityProfile::Low,
        AudioQualityProfile::Minimal => QualityProfile::Minimal,
    }
}

fn replay_gain_mode(mode: AppReplayGain) -> ReplayGainMode {
    match mode {
        AppReplayGain::Off => ReplayGainMode::Off,
        AppReplayGain::Track => ReplayGainMode::Track,
        AppReplayGain::Album => ReplayGainMode::Album,
    }
}

#[cfg(test)]
#[path = "settings_tests.rs"]
mod tests;
