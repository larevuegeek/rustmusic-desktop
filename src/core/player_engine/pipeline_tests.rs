use std::path::Path;

use karbon_audio::decoder::{AudioSpec, SampleFormat};
use karbon_audio::output::{HardwareFormat, HardwareSample, OutputFallback};
use karbon_audio::source::codec::AudioCodec;

use super::{ChainFacts, PipelineInfo};

fn hardware(rate: u32, exclusive: bool, dop: bool, bit_perfect: bool) -> HardwareFormat {
    HardwareFormat {
        sample_rate: rate,
        channels: 2,
        sample: HardwareSample::S32Le,
        valid_bits: 24,
        exclusive,
        bit_perfect,
        dop,
        period_frames: 1024,
        buffer_frames: 4096,
        note: None,
    }
}

fn facts(codec: AudioCodec, decoded: AudioSpec, hw: HardwareFormat) -> ChainFacts {
    ChainFacts {
        codec: Some(codec),
        decoded,
        dsd_to_pcm: None,
        dsd_filter_taps: None,
        downmixed: false,
        dsd_remodulated: false,
        resampled_from: None,
        replay_gain_db: None,
        fallback: None,
        hardware: hw,
        processed: false,
    }
}

fn flac(rate: u32) -> AudioSpec {
    AudioSpec { sample_rate: rate, channels: 2, format: SampleFormat::Int { bits: 24 } }
}

fn dsd64() -> AudioSpec {
    AudioSpec { sample_rate: 2_822_400, channels: 2, format: SampleFormat::Dsd }
}

fn json(info: &PipelineInfo) -> serde_json::Value {
    serde_json::to_value(info).unwrap()
}

#[test]
fn an_exclusive_native_rate_track_is_bit_perfect() {
    let info = PipelineInfo::new(&facts(AudioCodec::Flac, flac(96_000), hardware(96_000, true, false, true)), Path::new("a.flac"), "DAC", "high", "WASAPI");
    assert!(info.bit_perfect && info.exclusive && !info.dop && !info.resampler_active);
    assert_eq!((info.source_format.as_str(), info.source_bits), ("FLAC", 24));
    let value = json(&info);
    assert_eq!(value["fallback"], serde_json::Value::Null);
    assert_eq!(value["device_name"], "DAC");
}

#[test]
fn a_replay_gain_or_a_resampler_is_not_bit_perfect() {
    let mut gained = facts(AudioCodec::Flac, flac(44_100), hardware(44_100, true, false, true));
    gained.replay_gain_db = Some(-6.5);
    assert!(!PipelineInfo::new(&gained, Path::new("a.flac"), "", "", "").bit_perfect);
    let mut resampled = facts(AudioCodec::Flac, flac(44_100), hardware(48_000, true, false, true));
    resampled.resampled_from = Some(44_100);
    resampled.fallback = Some(OutputFallback::FormatRefused);
    let info = PipelineInfo::new(&resampled, Path::new("a.flac"), "", "", "");
    assert!(info.resampler_active && !info.bit_perfect);
    assert_eq!(json(&info)["fallback"], "format_refused");
}

#[test]
fn a_dsd_track_in_dop_keeps_its_carrier_rate() {
    let info = PipelineInfo::new(&facts(AudioCodec::Dsd, dsd64(), hardware(176_400, true, true, true)), Path::new("a.dsf"), "", "", "ALSA");
    assert!(info.dop && info.bit_perfect && !info.resampler_active);
    assert_eq!((info.source_format.as_str(), info.source_bits, info.output_sample_rate), ("DSD64", 1, 176_400));
    assert_eq!(info.dsd_to_pcm, None);
}

#[test]
fn dsd_converted_on_purpose_shows_no_fallback() {
    let mut converted = facts(AudioCodec::Dsd, dsd64(), hardware(176_400, false, false, false));
    converted.dsd_to_pcm = Some(176_400);
    let info = PipelineInfo::new(&converted, Path::new("a.dsf"), "", "", "");
    assert_eq!(info.dsd_to_pcm, Some(176_400));
    assert_eq!(info.dsd_decimation, Some(16));
    assert!(!info.resampler_active && !info.bit_perfect);
    assert_eq!(json(&info)["fallback"], serde_json::Value::Null);
}

#[test]
fn a_refused_dop_says_why_in_english() {
    let mut refused = facts(AudioCodec::Dsd, dsd64(), hardware(176_400, true, false, true));
    refused.dsd_to_pcm = Some(176_400);
    refused.fallback = Some(OutputFallback::DopRefused);
    assert_eq!(json(&PipelineInfo::new(&refused, Path::new("a.dsf"), "", "", ""))["fallback"], "dop_refused");
    refused.fallback = Some(OutputFallback::DeviceBusy);
    assert_eq!(json(&PipelineInfo::new(&refused, Path::new("a.dsf"), "", "", ""))["fallback"], "device_busy");
}

#[test]
fn lossy_formats_have_no_bit_depth() {
    let decoded = AudioSpec { sample_rate: 44_100, channels: 2, format: SampleFormat::Float };
    let info = PipelineInfo::new(&facts(AudioCodec::Mp3, decoded, hardware(44_100, false, false, false)), Path::new("a.mp3"), "", "", "");
    assert_eq!((info.source_format.as_str(), info.source_bits), ("MP3", 0));
    let wav = PipelineInfo::new(&facts(AudioCodec::Pcm, flac(44_100), hardware(44_100, false, false, false)), Path::new("a.WAV"), "", "", "");
    assert_eq!(wav.source_format, "WAV (PCM)");
}
