use super::{chain_mode, chain_summary, chain_text, pipeline_steps, readable_rate};
use crate::models::player::StepTone;
use serde_json::json;

#[test]
fn modes_follow_the_engine_description() {
    let shared = json!({ "api": "WASAPI", "exclusive": false });
    assert_eq!(chain_mode(&shared, 100), "shared");
    let exact = json!({ "api": "WASAPI", "exclusive": true, "bit_perfect": true });
    assert_eq!(chain_mode(&exact, 100), "bit-perfect");
    // Volume logiciel : le signal n'est plus intact.
    assert_eq!(chain_mode(&exact, 80), "exclusive");
    assert_eq!(chain_mode(&json!({ "resampler_active": true }), 100), "resampled");
    assert_eq!(chain_mode(&json!({ "dsd_to_pcm": 88200 }), 100), "dsd");
    assert_eq!(chain_mode(&json!({ "dsd_to_pcm": null, "exclusive": true }), 100), "exclusive");
    assert_eq!(chain_mode(&json!({ "api": "WASAPI", "exclusive": true, "dop": true }), 100), "dop");
}

#[test]
fn rates_read_in_khz_or_mhz() {
    assert!(readable_rate(44_100).ends_with(" kHz"));
    assert!(readable_rate(2_822_400).ends_with(" MHz"));
    assert_eq!(readable_rate(800), "800 Hz");
}

#[test]
fn a_resampled_dsd_track_lists_every_step_from_file_to_dac() {
    let info = json!({
        "source_format": "DSD64", "source_sample_rate": 2_822_400, "source_bits": 1, "source_channels": 2,
        "dsd_to_pcm": 88_200, "dsd_filter_taps": 2048, "dsd_decimation": 32,
        "output_sample_rate": 48_000, "output_channels": 2, "resampler_active": true, "api": "WASAPI", "exclusive": false,
    });
    let steps = pipeline_steps(&info, "DAC".into());
    let tones: Vec<_> = steps.iter().map(|s| s.tone).collect();
    assert_eq!(tones, [StepTone::Neutral, StepTone::Amber, StepTone::Amber, StepTone::Neutral]);
    assert!(steps[0].value.starts_with("DSD64"));
    assert!(steps[0].value.ends_with("1 bit"));
    assert!(steps[1].value.starts_with("DSD → PCM"));
    assert_eq!(steps[3].value, "DAC");
}

#[test]
fn a_pcm_track_on_its_native_rate_has_a_source_and_an_output() {
    let info = json!({
        "source_format": "FLAC", "source_sample_rate": 44_100, "source_bits": 16, "source_channels": 2,
        "output_sample_rate": 44_100, "output_channels": 2, "api": "WASAPI", "exclusive": true,
    });
    let steps = pipeline_steps(&info, "Fosi K7".into());
    assert_eq!(steps.len(), 2);
    assert!(steps[0].value.contains("16 bit"));
    assert!(steps[1].detail.as_deref().is_some_and(|d| d.ends_with("WASAPI exclusive")));
}

#[test]
fn a_file_sent_as_wav_says_so() {
    let mut info = json!({
        "converted_to": "WAV 24 bit", "source_format": "ALAC", "source_sample_rate": 96_000, "source_bits": 24, "source_channels": 2,
        "output_sample_rate": 96_000, "output_bits": 24, "output_channels": 2, "device_name": "Ampli",
    });
    assert_eq!(chain_mode(&info, 100), "converted");
    let steps = pipeline_steps(&info, "Ampli".into());
    assert_eq!((steps.len(), steps[1].value.as_str(), steps[1].tone, steps[1].detail.is_none()), (3, "ALAC → WAV 24 bit", StepTone::Neutral, true));
    assert!(steps[2].detail.as_deref().is_some_and(|d| d.ends_with("UPnP")));
    // Fréquence réduite : le signal est recalculé, l'étape le montre.
    info["output_sample_rate"] = 48_000.into();
    let steps = pipeline_steps(&info, "Ampli".into());
    assert!(steps[1].tone == StepTone::Amber && steps[1].detail.as_deref().is_some_and(|d| d.contains('→')));
}

#[test]
fn the_summary_shows_the_output_rate_only_when_it_differs() {
    let dsd = json!({ "source_format": "DSD64", "source_sample_rate": 2_822_400, "output_sample_rate": 48_000 });
    let summary = chain_summary(&dsd);
    assert!(summary.starts_with("DSD64 · ") && summary.contains(" MHz → ") && summary.ends_with(" kHz"), "{summary}");
    let native = json!({ "source_format": "FLAC", "source_sample_rate": 44_100, "output_sample_rate": 44_100 });
    assert!(!chain_summary(&native).contains('→'));
}

#[test]
fn the_copied_text_lists_the_state_every_step_and_the_profile() {
    let info = json!({
        "source_format": "FLAC", "source_sample_rate": 44_100, "source_bits": 16, "source_channels": 2,
        "output_sample_rate": 44_100, "output_channels": 2, "api": "WASAPI", "exclusive": true,
    });
    let steps = pipeline_steps(&info, "Fosi K7".into());
    let text = chain_text("Bit-perfect", None, &steps, Some("Qualité maximale"));
    let lines: Vec<_> = text.lines().collect();
    assert_eq!(lines.len(), 4);
    assert!(lines[0].ends_with("Bit-perfect"));
    assert!(lines[2].contains("Fosi K7"));
    assert!(lines[3].ends_with("Qualité maximale"));
}

#[test]
fn the_fallback_code_is_read_in_english() {
    use super::fallback_message;
    assert!(fallback_message(&json!({ "fallback": null })).is_none());
    assert_eq!(fallback_message(&json!({ "fallback": "device_busy" })), Some(karbon_ui::intl::t("pipeline.fallback_device_busy")));
    // Conversion demandée (DSD natif désactivé) : rien à expliquer.
    assert!(fallback_message(&json!({ "dsd_to_pcm": 176_400, "exclusive": true, "resampler_active": false, "fallback": null })).is_none());
    // Fréquence refusée en exclusif : la phrase dit laquelle.
    let rate = json!({ "exclusive": true, "resampler_active": true, "fallback": "format_refused", "source_sample_rate": 44_100, "output_sample_rate": 48_000 });
    assert!(fallback_message(&rate).is_some_and(|m| m != karbon_ui::intl::t("pipeline.fallback_format_refused")));
}

#[test]
fn the_output_names_its_api_and_mode() {
    let dop = json!({ "api": "ALSA", "dop": true, "exclusive": true, "output_sample_rate": 176_400 });
    let steps = pipeline_steps(&dop, "DAC".into());
    assert!(steps.last().unwrap().detail.as_deref().is_some_and(|d| d.contains("ALSA · ")));
    let shared = json!({ "api": "CoreAudio", "exclusive": false });
    assert!(pipeline_steps(&shared, "DAC".into()).last().unwrap().detail.as_deref().is_some_and(|d| d.ends_with("CoreAudio shared")));
}
