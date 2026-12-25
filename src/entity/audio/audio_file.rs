use serde::{Deserialize, Serialize};

use crate::entity::audio::audio_tags::AudioTags;

#[derive(Serialize, Deserialize, Debug)]
pub struct AudioFile {
    pub path: String,
    pub audio_format: AudioFormat,
    pub file_size: u64,
    pub duration: f32,
    pub bits_per_sample: u32,
    pub bitrate: u32,
    pub sample_rate: u32,
    pub channels: usize,
    pub track_id: Option<u32>,
    pub tags: AudioTags,
    /// Feuille CUE intégrée (tag CUESHEET), lue au scan.
    #[serde(skip)]
    pub cue_sheet: Option<String>,
}

impl Default for AudioFile {
    fn default() -> Self {
        Self {
            path: String::new(),
            audio_format: AudioFormat::Unknown,
            file_size: 0,
            duration: 0.0,
            bits_per_sample: 0,
            bitrate: 0,
            sample_rate: 0,
            channels: 0,
            track_id: None,
            tags: AudioTags::new(),
            cue_sheet: None,
        }
    }
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub enum AudioFormat {
    MP3,
    FLAC,
    OGG,
    ALAC,
    AAC,
    DFF,
    DSF,
    WAV,
    AIFF,
    APE,
    WavPack,
    TTA,
    Musepack,
    WMA,
    DTS,
    AC3,
    EAC3,
    Unknown,
}

impl AudioFile {
    pub fn new(path: String) -> Self {
        AudioFile {
            path,
            audio_format: AudioFormat::Unknown,
            file_size: 0,
            duration: 0.0,
            bits_per_sample: 0,
            bitrate: 0,
            sample_rate: 0,
            channels: 0,
            track_id: None,
            tags: AudioTags::new(),
            cue_sheet: None,
        }
    }
}
