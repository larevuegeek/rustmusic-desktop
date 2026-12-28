//! La chaîne du morceau entendu (`playback-pipeline`), d'après l'état de karbon-audio.

use std::path::Path;

use karbon_audio::decoder::{AudioSpec, SampleFormat};
use karbon_audio::output::{HardwareFormat, OutputFallback};
use karbon_audio::player::PlayerStatus;
use karbon_audio::source::codec::AudioCodec;
use serde::Serialize;

/// Ce que l'interface lit ; `fallback` est le code anglais de `OutputFallback`.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PipelineInfo {
    pub source_format: String,
    /// Fréquence du fichier (débit binaire en DSD).
    pub source_sample_rate: u32,
    /// 1 en DSD ; 0 quand le fichier n'en a pas (avec perte).
    pub source_bits: u32,
    pub source_channels: u16,
    /// DSD converti en PCM à cette fréquence.
    pub dsd_to_pcm: Option<u32>,
    /// Coefficients du passe-bas de Blackman qui précède le rééchantillonneur.
    pub dsd_filter_taps: Option<u32>,
    pub dsd_decimation: Option<u32>,
    /// Fréquence ouverte sur la carte (porteuse en DoP).
    pub output_sample_rate: u32,
    pub output_channels: u16,
    pub device_name: String,
    pub resampler_active: bool,
    pub quality_profile: String,
    /// « WASAPI », « ALSA », « CoreAudio », « AirPlay »…
    pub api: String,
    pub exclusive: bool,
    pub dop: bool,
    /// Échantillons du fichier intacts jusqu'à la carte (le volume est jugé par l'interface).
    pub bit_perfect: bool,
    pub downmixed: bool,
    pub dsd_remodulated: bool,
    pub replay_gain_db: Option<f32>,
    pub fallback: Option<OutputFallback>,
}

/// Les faits utiles de l'état du lecteur (karbon les garde `non_exhaustive`).
#[derive(Debug, Clone, PartialEq)]
pub struct ChainFacts {
    pub codec: Option<AudioCodec>,
    pub decoded: AudioSpec,
    pub dsd_to_pcm: Option<u32>,
    pub dsd_filter_taps: Option<u32>,
    pub downmixed: bool,
    pub dsd_remodulated: bool,
    pub resampled_from: Option<u32>,
    pub replay_gain_db: Option<f32>,
    pub fallback: Option<OutputFallback>,
    pub hardware: HardwareFormat,
    /// Vitesse différente de 1 ou égaliseur actif : le signal est traité.
    pub processed: bool,
}

impl ChainFacts {
    pub fn from_status(status: &PlayerStatus) -> Option<Self> {
        let chain = status.chain.as_ref()?;
        Some(Self {
            codec: chain.codec,
            decoded: chain.decoded,
            dsd_to_pcm: chain.dsd_to_pcm,
            dsd_filter_taps: chain.dsd_filter_taps,
            downmixed: chain.downmixed,
            dsd_remodulated: chain.dsd_remodulated,
            resampled_from: chain.resampled_from,
            replay_gain_db: chain.replay_gain_db,
            fallback: chain.fallback,
            hardware: status.hardware.clone()?,
            processed: status.speed != 1.0 || status.equalizer_active,
        })
    }
}

impl PipelineInfo {
    /// `path` : le fichier entendu (nom du format PCM) ; `device` : la sortie ouverte.
    pub fn new(facts: &ChainFacts, path: &Path, device: &str, profile: &str, api: &str) -> Self {
        let hw = &facts.hardware;
        let decoded = facts.decoded;
        let dsd = decoded.format == SampleFormat::Dsd;
        let pcm_rate = facts.dsd_to_pcm.unwrap_or(decoded.sample_rate);
        let resampler_active = !hw.dop && (facts.resampled_from.is_some() || hw.sample_rate != pcm_rate);
        let gain = facts.replay_gain_db.is_some_and(|db| db != 0.0);
        let altered = resampler_active || facts.dsd_to_pcm.is_some() || facts.downmixed || facts.dsd_remodulated || gain || facts.processed;
        Self {
            source_format: format_label(facts.codec, decoded, path),
            source_sample_rate: decoded.sample_rate,
            source_bits: source_bits(facts.codec, decoded),
            source_channels: decoded.channels,
            dsd_to_pcm: facts.dsd_to_pcm,
            dsd_filter_taps: facts.dsd_filter_taps,
            dsd_decimation: facts.dsd_to_pcm.filter(|_| dsd).and_then(|rate| (rate > 0).then(|| decoded.sample_rate / rate)),
            output_sample_rate: hw.sample_rate,
            output_channels: hw.channels,
            device_name: device.to_string(),
            resampler_active,
            quality_profile: profile.to_string(),
            api: api.to_string(),
            exclusive: hw.exclusive,
            dop: hw.dop,
            bit_perfect: hw.bit_perfect && !altered,
            downmixed: facts.downmixed,
            dsd_remodulated: facts.dsd_remodulated,
            replay_gain_db: facts.replay_gain_db,
            fallback: facts.fallback,
        }
    }
}

/// « FLAC », « DSD64 », « WAV »…
pub(crate) fn format_label(codec: Option<AudioCodec>, decoded: AudioSpec, path: &Path) -> String {
    if decoded.format == SampleFormat::Dsd {
        let label = crate::helper::audio::dsd_label(decoded.sample_rate);
        return if codec == Some(AudioCodec::Dst) { label.replace("DSD", "DST") } else { label };
    }
    let name = match codec {
        Some(AudioCodec::Flac) => "FLAC",
        Some(AudioCodec::Mp1) => "MP1",
        Some(AudioCodec::Mp2) => "MP2",
        Some(AudioCodec::Mp3) => "MP3",
        Some(AudioCodec::Aac) => "AAC",
        Some(AudioCodec::Alac) => "ALAC",
        Some(AudioCodec::Vorbis) => "OGG Vorbis",
        Some(AudioCodec::Opus) => "Opus",
        Some(AudioCodec::Wma) => "WMA",
        Some(AudioCodec::Ape) => "APE",
        Some(AudioCodec::WavPack) => "WavPack",
        Some(AudioCodec::Tta) => "TTA",
        Some(AudioCodec::Musepack) => "Musepack",
        Some(AudioCodec::Dts) => "DTS",
        Some(AudioCodec::Ac3) => "AC-3",
        Some(AudioCodec::Eac3) => "E-AC-3",
        Some(AudioCodec::Pcm) | None => {
            let extension = path.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase);
            return match extension.as_deref() {
                Some("aif" | "aiff") => "AIFF".into(),
                Some("wav") => "WAV (PCM)".into(),
                _ => "PCM".into(),
            };
        }
        Some(other) => return format!("{other:?}").to_uppercase(),
    };
    name.into()
}

/// Profondeur du fichier ; les formats avec perte n'en ont pas.
pub(crate) fn source_bits(codec: Option<AudioCodec>, decoded: AudioSpec) -> u32 {
    let lossless = matches!(
        codec,
        Some(AudioCodec::Flac | AudioCodec::Alac | AudioCodec::Pcm | AudioCodec::Ape | AudioCodec::WavPack | AudioCodec::Tta | AudioCodec::Wma | AudioCodec::Dts) | None
    );
    match decoded.format {
        SampleFormat::Dsd => 1,
        SampleFormat::Int { bits } if lossless => u32::from(bits),
        SampleFormat::Float if lossless && !matches!(codec, Some(AudioCodec::Wma | AudioCodec::Dts)) => 32,
        _ => 0,
    }
}

#[cfg(test)]
#[path = "pipeline_tests.rs"]
mod tests;
