use karbon_audio::player::{DsdOutput, MultichannelDsd, ReplayGainMode};

use super::*;

#[test]
fn the_volume_stays_linear_and_untouched_at_100() {
    assert_eq!(volume_gain(100), 1.0);
    assert_eq!(volume_gain(80), 0.8);
    assert_eq!(volume_gain(0), 0.0);
    assert_eq!(volume_gain(250), 1.0);
}

#[test]
fn the_options_follow_the_settings() {
    let settings = EngineSettings {
        exclusive: true,
        dsd_native: true,
        release_on_pause: true,
        replay_gain: AppReplayGain::Album,
        preamp_db: -3.0,
        volume: 100,
        ..EngineSettings::default()
    };
    let options = settings.player_options(Some("DAC".into()), 1.5);
    assert_eq!(options.output.device_id.as_deref(), Some("DAC"));
    assert!(options.output.exclusive);
    assert_eq!(options.dsd_output, DsdOutput::Native);
    assert_eq!(options.multichannel_dsd, MultichannelDsd::StereoDsd);
    assert_eq!(options.release_after_pause, Some(RELEASE_AFTER_PAUSE));
    assert_eq!(options.dsd_buffer_seconds, DSD_BUFFER_SECONDS);
    assert_eq!(options.volume, 1.0);
    assert_eq!(options.speed, 1.5);
    assert_eq!(options.replay_gain.mode, ReplayGainMode::Album);
    assert_eq!(options.replay_gain.preamp_db, -3.0);
    assert_eq!(options.replay_gain.fallback_db, 0.0);
    assert!(options.replay_gain.prevent_clipping);
}

#[test]
fn dsd_is_converted_and_the_output_kept_while_paused_by_default() {
    let options = EngineSettings::default().player_options(None, 1.0);
    assert_eq!(options.dsd_output, DsdOutput::Pcm);
    assert_eq!(options.release_after_pause, None);
    assert!(!options.output.exclusive);
}

#[test]
fn the_quality_profile_sets_the_output_buffer() {
    let low = EngineSettings { profile: AudioQualityProfile::Low, ..EngineSettings::default() };
    assert_eq!(low.player_options(None, 1.0).output.buffer_ms, 100);
    let high = EngineSettings { profile: AudioQualityProfile::High, ..EngineSettings::default() };
    assert_eq!(high.player_options(None, 1.0).output.buffer_ms, 0);
}

#[test]
fn only_output_settings_rebuild_the_player() {
    let base = EngineSettings::default();
    let louder = EngineSettings { volume: 30, gapless: false, preamp_db: 2.0, ..base.clone() };
    assert_eq!(base.output_key(), louder.output_key());
    let exclusive = EngineSettings { exclusive: true, ..base.clone() };
    assert_ne!(base.output_key(), exclusive.output_key());
    let device = EngineSettings { device: Some("DAC".into()), ..base.clone() };
    assert_ne!(base.output_key(), device.output_key());
}

/// Sortie choisie dans le système pendant une lecture exclusive (#123).
#[test]
fn an_output_yielded_to_the_system_plays_shared() {
    let direct = EngineSettings { exclusive: true, dsd_native: true, ..EngineSettings::default() };
    let yielded = EngineSettings { output_yielded: true, ..direct.clone() };
    let options = yielded.player_options(None, 1.0);
    assert!(!options.output.exclusive);
    assert_eq!(options.dsd_output, DsdOutput::Pcm);
    assert_ne!(direct.output_key(), yielded.output_key(), "le lecteur est recréé");
    // Déjà en partagé : rien à rouvrir.
    let shared = EngineSettings::default();
    assert_eq!(shared.output_key(), EngineSettings { output_yielded: true, ..shared.clone() }.output_key());
}

#[test]
fn the_multichannel_setting_maps_to_karbon() {
    assert_eq!(multichannel_dsd_from(None), MultichannelDsd::StereoDsd, "DSD stéréo par défaut, comme la 0.5");
    assert_eq!(multichannel_dsd_from(Some("stereo_dsd")), MultichannelDsd::StereoDsd);
    assert_eq!(multichannel_dsd_from(Some("pcm")), MultichannelDsd::Pcm);
    assert_eq!(multichannel_dsd_from(Some("n'importe quoi")), MultichannelDsd::StereoDsd);
    for mode in [MultichannelDsd::Pcm, MultichannelDsd::StereoDsd] {
        assert_eq!(multichannel_dsd_from(Some(multichannel_dsd_value(mode))), mode);
    }
    let pcm = EngineSettings { multichannel_dsd: MultichannelDsd::Pcm, ..EngineSettings::default() };
    assert_eq!(pcm.player_options(None, 1.0).multichannel_dsd, MultichannelDsd::Pcm);
    assert_ne!(pcm.output_key(), EngineSettings::default().output_key(), "le lecteur est recréé");
}

#[test]
fn airplay_opens_shared_and_converts_dsd() {
    let device = karbon_audio::output::airplay::AirplayDevice {
        id: "airplay:0011223344@Salon".into(),
        name: "Salon".into(),
        model: String::new(),
        ip: std::net::Ipv4Addr::new(192, 168, 1, 30),
        port: 7000,
        encryption: karbon_audio::output::airplay::AirplayEncryption::None,
        display: karbon_audio::output::airplay::AirplayDisplay::default(),
    };
    let settings = EngineSettings { exclusive: true, dsd_native: true, airplay: Some(device.into()), ..EngineSettings::default() };
    let options = settings.player_options(None, 1.0);
    assert!(!options.output.exclusive);
    assert_eq!(options.dsd_output, DsdOutput::Pcm);
    assert_ne!(settings.output_key(), EngineSettings { airplay: None, ..settings.clone() }.output_key());
}
