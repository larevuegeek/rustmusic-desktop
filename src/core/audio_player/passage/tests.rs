use std::path::{Path, PathBuf};

use symphonia::core::codecs::audio::AudioDecoderOptions;
use symphonia::core::formats::{FormatReader, SeekMode, SeekTo};
use symphonia::core::units::Timestamp;

use super::cut;
use crate::core::audio_player::audio_utils::convert_audio_buffer_to_interleaved;
use crate::core::audio_player::codecs::codec_registry;
use crate::core::audio_player::passage_file::open;
use crate::core::cue::passage::{position, Passage};

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("fixtures").join(name)
}

struct Decoded {
    samples: Vec<f32>,
    channels: usize,
    rate: u32,
    /// Longueur annoncée, en échantillons par canal.
    announced: Option<u64>,
}

/// Décode un passage ; `seek`, en échantillons depuis son début, est demandé avant la lecture.
fn decode(path: &Path, start: u64, end: Option<u64>, seek: Option<i64>) -> Decoded {
    let mut reader = open(path, &Passage { start, end, ..Passage::default() }).unwrap_or_else(|e| panic!("{} : {e}", path.display()));
    let track = reader.tracks()[0].clone();
    let params = track.codec_params.as_ref().unwrap().audio().unwrap().clone();
    let channels = params.channels.as_ref().unwrap().count();
    let mut decoder = codec_registry().make_audio_decoder(&params, &AudioDecoderOptions::default()).unwrap();
    if let Some(ts) = seek {
        let reached = reader.seek(SeekMode::Coarse, SeekTo::Timestamp { ts: Timestamp::new(ts), track_id: track.id }).unwrap();
        assert_eq!(reached.actual_ts.get(), ts, "saut inexact");
    }
    let mut samples = Vec::new();
    while let Some(packet) = reader.next_packet().unwrap() {
        let buffer = decoder.decode(&packet).unwrap();
        let mut block = convert_audio_buffer_to_interleaved(&buffer, channels);
        cut(&mut block, channels, &packet);
        samples.extend(block);
    }
    Decoded { samples, channels, rate: params.sample_rate.unwrap(), announced: track.num_frames }
}

/// Toutes les pistes mises bout à bout redonnent le fichier ; rend l'écart le plus grand.
fn split_and_join(path: &Path, cuts: &[u64]) -> f32 {
    let whole = decode(path, 0, None, None);
    let mut joined = Vec::new();
    let mut start = 0;
    for end in cuts.iter().map(|c| Some(*c)).chain([None]) {
        let part = decode(path, start, end, None);
        let frames = (part.samples.len() / part.channels) as u64;
        if let Some(end) = end {
            assert_eq!(frames, position(end, whole.rate.into()) - position(start, whole.rate.into()), "{} : longueur de {start}-{end}", path.display());
        }
        assert_eq!(Some(frames), part.announced, "{} : durée annoncée", path.display());
        joined.extend(part.samples);
        start = end.unwrap_or(0);
    }
    assert_eq!(joined.len(), whole.samples.len(), "{} : échantillons perdus ou doublés", path.display());
    joined.iter().zip(&whole.samples).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max)
}

#[test]
fn lossless_tracks_put_end_to_end_give_back_the_file() {
    for name in ["flac16.flac", "flac24.flac", "alac16.m4a", "alac24.m4a", "wav24.wav", "aiff16.aiff", "aiff24.aiff"] {
        assert_eq!(split_and_join(&fixture(name), &[1, 7, 8, 15]), 0.0, "{name}");
    }
}

#[test]
fn a_passage_holds_exactly_its_samples() {
    let file = fixture("flac16.flac");
    let whole = decode(&file, 0, None, None);
    let part = decode(&file, 5, Some(12), None);
    let at = |frames| position(frames, whole.rate.into()) as usize * whole.channels;
    assert!(part.samples == whole.samples[at(5)..at(12)]);
}

#[test]
fn opus_tracks_meet_without_a_gap() {
    // Le codec repart avec un quart de seconde d'avance : la jointure ne s'entend pas.
    assert!(split_and_join(&fixture("opus.opus"), &[6, 13]) < 0.02);
}

#[test]
fn seeking_inside_a_passage_is_exact_and_stays_inside() {
    for name in ["flac24.flac", "alac16.m4a", "wav24.wav"] {
        let file = fixture(name);
        let part = decode(&file, 4, Some(18), None);
        for ts in [0, 1, 1000, 5000] {
            let after = decode(&file, 4, Some(18), Some(ts));
            assert!(after.samples == part.samples[ts as usize * part.channels..], "{name} : saut à {ts}");
        }
    }
}

#[test]
fn bounds_outside_the_file_are_refused_or_shortened() {
    let file = fixture("flac16.flac");
    assert!(open(&file, &Passage { start: 75 * 60, end: None, ..Passage::default() }).is_err());
    let long = decode(&file, 10, Some(75 * 60), None);
    let last = decode(&file, 10, None, None);
    assert!(long.samples == last.samples);
    assert_eq!(long.announced, last.announced);
}
