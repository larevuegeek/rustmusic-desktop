use std::path::{Path, PathBuf};

use karbon_audio::decoder::{open_audio_decoder, AudioDecoder, AudioPlanes, DecoderOptions, SampleFormat};

use super::{float_sample, int_sample, prune, render, servable};
use crate::core::cue::passage::{self, Passage};

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("fixtures").join(name)
}

fn served(name: &str, number: u32, start: u64, end: Option<u64>) -> PathBuf {
    let track = PathBuf::from(crate::core::cue::virtual_path::build(fixture(name).to_str().unwrap(), number));
    passage::register(&track, Passage { start, end, ..Passage::default() });
    servable(&track).unwrap()
}

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rustmusic-cue-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn the_extract_holds_the_original_samples() {
    for (name, raw, bytes, number) in [("flac16.flac", "ref16.raw", 2, 91), ("flac24.flac", "ref24.raw", 3, 92)] {
        let file = served(name, number, 3, Some(9));
        let wav = std::fs::read(&file).unwrap();
        let reference = std::fs::read(fixture(raw)).unwrap();
        let rate = u32::from_le_bytes(wav[24..28].try_into().unwrap()) as usize;
        let channels = u16::from_le_bytes([wav[22], wav[23]]) as usize;
        let at = |frames: usize| frames * rate / 75 * channels * bytes;
        assert!(wav[44..] == reference[at(3)..at(9)], "{name} : extrait altéré");
        assert_eq!(u32::from_le_bytes(wav[40..44].try_into().unwrap()) as usize, wav.len() - 44);
        // Relisible, et de la durée du passage.
        let decoder = open_audio_decoder(&file, DecoderOptions::default()).unwrap();
        assert_eq!(decoder.total_frames(), Some((6 * rate / 75) as u64));
        // Redemandé : le même fichier, pas une seconde écriture.
        assert_eq!(served(name, number, 3, Some(9)), file);
        assert_ne!(served(name, number, 3, Some(10)), file);
    }
}

/// Échantillons entrelacés, en entiers de la profondeur du WAV.
fn decode_ints(decoder: &mut dyn AudioDecoder, bytes: u16) -> Vec<i32> {
    let spec = decoder.spec();
    let mut out = Vec::new();
    while let Some(block) = decoder.next_block().unwrap() {
        for i in 0..block.frames {
            for c in 0..usize::from(spec.channels) {
                out.push(match block.planes {
                    AudioPlanes::Int(p) => int_sample(p[c][i], spec.format, bytes),
                    AudioPlanes::Float(p) => float_sample(p[c][i], bytes),
                    AudioPlanes::Dsd(_) => unreachable!(),
                });
            }
        }
    }
    out
}

/// Échantillons d'un extrait WAV écrit par `render`.
fn wav_samples(wav: &[u8]) -> (Vec<i32>, u16) {
    let bytes = u16::from_le_bytes([wav[34], wav[35]]) / 8;
    let samples = wav[44..]
        .chunks_exact(usize::from(bytes))
        .map(|s| match s {
            [a, b] => i32::from(i16::from_le_bytes([*a, *b])),
            [a, b, c] => i32::from_le_bytes([0, *a, *b, *c]) >> 8,
            _ => unreachable!(),
        })
        .collect();
    (samples, bytes)
}

/// Extraits bout à bout face au fichier entier ; rend l'écart le plus grand.
fn split_and_join(name: &str, cuts: &[u64]) -> i32 {
    let audio = fixture(name);
    let dir = scratch(&format!("join-{}", name.replace('.', "-")));
    let mut joined = Vec::new();
    let mut bytes = 0;
    let mut start = 0;
    for (i, end) in cuts.iter().map(|c| Some(*c)).chain([None]).enumerate() {
        let to = dir.join(format!("{i}.wav"));
        render(&audio, &Passage { start, end, ..Passage::default() }, &to).unwrap();
        let wav = std::fs::read(&to).unwrap();
        let (part, b) = wav_samples(&wav);
        let (rate, channels) = (u32::from_le_bytes(wav[24..28].try_into().unwrap()) as u64, u64::from(u16::from_le_bytes([wav[22], wav[23]])));
        if let Some(end) = end {
            assert_eq!(part.len() as u64, (end * rate / 75 - start * rate / 75) * channels, "{name} : longueur de {start}-{end}");
        }
        joined.extend(part);
        bytes = b;
        start = end.unwrap_or(0);
    }
    let mut whole = open_audio_decoder(&audio, DecoderOptions::default()).unwrap();
    let whole = decode_ints(whole.as_mut(), bytes);
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(joined.len(), whole.len(), "{name} : échantillons perdus ou doublés");
    joined.iter().zip(&whole).map(|(a, b)| (a - b).abs()).max().unwrap_or(0)
}

#[test]
fn lossless_extracts_put_end_to_end_give_back_the_file() {
    for name in ["flac16.flac", "flac24.flac", "alac16.m4a", "alac24.m4a", "wav24.wav", "aiff16.aiff", "aiff24.aiff"] {
        assert_eq!(split_and_join(name, &[1, 7, 8, 15]), 0, "{name}");
    }
}

#[test]
fn opus_extracts_meet_without_a_gap() {
    // Le codec repart avec son préroulage : la jointure ne s'entend pas (moins de 2 % de la pleine échelle, comme la 0.5).
    assert!(split_and_join("opus.opus", &[6, 13]) < 656);
}

#[test]
fn the_wav_depth_follows_the_source() {
    let dir = scratch("depth");
    for (name, bytes) in [("flac16.flac", 2), ("flac24.flac", 3), ("alac16.m4a", 2), ("alac24.m4a", 3), ("aiff24.aiff", 3), ("opus.opus", 2)] {
        let to = dir.join(format!("{name}.wav"));
        render(&fixture(name), &Passage { start: 1, end: Some(3), ..Passage::default() }, &to).unwrap();
        let wav = std::fs::read(&to).unwrap();
        assert_eq!(u16::from_le_bytes([wav[34], wav[35]]), bytes * 8, "{name}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn bounds_outside_the_file_are_refused_or_shortened() {
    let dir = scratch("bounds");
    let audio = fixture("flac16.flac");
    assert!(render(&audio, &Passage { start: 75 * 60, end: None, ..Passage::default() }, &dir.join("a.wav")).is_err());
    render(&audio, &Passage { start: 10, end: Some(75 * 60), ..Passage::default() }, &dir.join("long.wav")).unwrap();
    render(&audio, &Passage { start: 10, end: None, ..Passage::default() }, &dir.join("last.wav")).unwrap();
    assert!(std::fs::read(dir.join("long.wav")).unwrap() == std::fs::read(dir.join("last.wav")).unwrap());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn integers_are_shifted_exactly() {
    let int = |bits| SampleFormat::Int { bits };
    assert_eq!(int_sample(-128, int(8), 2), -32768);
    assert_eq!(int_sample(1234, int(16), 2), 1234);
    assert_eq!(int_sample(-8_388_608, int(24), 3), -8_388_608);
    assert_eq!(int_sample(1, int(20), 3), 16);
    assert_eq!(int_sample(i32::MAX, int(32), 3), 8_388_607);
    assert_eq!(float_sample(1.0, 2), 32767);
    assert_eq!(float_sample(-1.0, 3), -8_388_608);
}

/// Un DSF stéréo de `bytes` octets par canal, chacun disant sa place.
fn dsf(bytes: usize) -> (Vec<u8>, [Vec<u8>; 2]) {
    let channel = |c: usize| (0..bytes).map(|i| (i.wrapping_mul(31) >> 3) as u8 ^ (c as u8 * 0x55)).collect::<Vec<u8>>();
    let channels = [channel(0), channel(1)];
    let mut data = Vec::new();
    for from in (0..bytes).step_by(4096) {
        for c in &channels {
            let block = &c[from..bytes.min(from + 4096)];
            data.extend(block);
            data.resize(data.len() + 4096 - block.len(), 0);
        }
    }
    let mut file = super::dsf_header(2_822_400, 2, bytes as u64 * 8, data.len() as u64);
    file.extend(data);
    (file, channels)
}

/// Octets d'un canal tels que rangés dans le fichier DSF (blocs de 4096 entrelacés).
fn dsf_channel(file: &[u8], channel: usize, channels: usize) -> Vec<u8> {
    let samples = u64::from_le_bytes(file[64..72].try_into().unwrap()) as usize;
    let data = &file[super::DSF_HEADER as usize..];
    let mut out: Vec<u8> = data.chunks(4096).skip(channel).step_by(channels).flatten().copied().collect();
    out.truncate(samples / 8);
    out
}

#[test]
fn a_dsd_extract_stays_dsd_bit_for_bit() {
    const FRAME: usize = 4704;
    let dir = scratch("dsf");
    let audio = dir.join("album.dsf");
    let (bytes, channels) = dsf(FRAME * 20 + 1000);
    std::fs::write(&audio, &bytes).unwrap();

    let track = PathBuf::from(crate::core::cue::virtual_path::build(audio.to_str().unwrap(), 2));
    passage::register(&track, Passage { start: 3, end: Some(11), ..Passage::default() });
    assert_eq!(super::served_extension(&track), "dsf");
    let file = servable(&track).unwrap();
    assert_eq!(file.extension().unwrap(), "dsf");
    let extract = std::fs::read(&file).unwrap();
    assert_eq!(extract.len(), u64::from_le_bytes(extract[12..20].try_into().unwrap()) as usize);

    // Dans le fichier : octet pour octet ceux de l'album.
    for (c, channel) in channels.iter().enumerate() {
        assert!(dsf_channel(&extract, c, 2) == channel[FRAME * 3..FRAME * 11], "canal {c} altéré");
    }
    // Relu par karbon-audio : même fréquence, même durée, mêmes bits (MSB-first).
    let mut decoder = open_audio_decoder(&file, DecoderOptions::default()).unwrap();
    let spec = decoder.spec();
    assert_eq!((spec.sample_rate, spec.channels, spec.format), (2_822_400, 2, SampleFormat::Dsd));
    assert_eq!(decoder.total_frames(), Some((FRAME * 8 * 8) as u64));
    let mut out = [Vec::new(), Vec::new()];
    while let Some(block) = decoder.next_block().unwrap() {
        for (c, all) in out.iter_mut().enumerate() {
            all.extend_from_slice(block.dsd_plane(c).unwrap());
        }
    }
    for (all, channel) in out.iter().zip(&channels) {
        let expected: Vec<u8> = channel[FRAME * 3..FRAME * 11].iter().map(|b| b.reverse_bits()).collect();
        assert!(*all == expected, "extrait relu altéré");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn ordinary_files_are_served_as_they_are() {
    let file = fixture("flac16.flac");
    assert_eq!(servable(&file).unwrap(), file);
    assert!(servable(Path::new("/m/inconnu.flac#cue/1")).is_err());
}

#[test]
fn the_oldest_extracts_leave_first() {
    let dir = std::env::temp_dir().join(format!("rustmusic-cue-cache-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    for (i, name) in ["a", "b", "c"].iter().enumerate() {
        let path = dir.join(name);
        std::fs::write(&path, [0; 100]).unwrap();
        let when = std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1000 + i as u64);
        std::fs::File::options().write(true).open(&path).unwrap().set_modified(when).unwrap();
    }
    prune(&dir, &dir.join("a"), 200);
    assert!(dir.join("a").exists() && !dir.join("b").exists() && dir.join("c").exists());
    let _ = std::fs::remove_dir_all(&dir);
}

/// APE, WMA, DTS… pour un lecteur réseau : un WAV du morceau entier, en stéréo.
#[test]
fn formats_a_network_player_cannot_read_become_a_stereo_wav() {
    for (name, bytes) in [("ape16.ape", 2), ("wavpack32.wv", 3), ("tta16.tta", 2), ("musepack.mpc", 2), ("wma.wma", 2), ("dts51.dts", 2), ("ac3_51.ac3", 2), ("eac3.eac3", 2)] {
        let path = fixture(name);
        assert!(super::needs_extract(&path));
        assert_eq!(super::served_extension(&path), "wav", "{name}");
        assert_eq!(super::served_channels(&path, 6), 2);
        let file = servable(&path).unwrap();
        let (wav, depth) = wav_samples(&std::fs::read(&file).unwrap());
        assert_eq!(depth, bytes, "{name}");
        assert!(wav.iter().any(|s| *s != 0), "{name} : silence");

        let mut source = open_audio_decoder(&path, DecoderOptions::default()).unwrap();
        let channels = source.spec().channels;
        let whole = decode_ints(source.as_mut(), bytes);
        assert_eq!(wav.len() / 2, whole.len() / usize::from(channels), "{name} : durée");
        if channels == 2 {
            assert!(wav == whole, "{name} : échantillons");
        }
        assert_eq!(open_audio_decoder(&file, DecoderOptions::default()).unwrap().spec().channels, 2);
        assert_eq!(servable(&path).unwrap(), file);
    }
    let flac = fixture("flac16.flac");
    assert_eq!((servable(&flac).unwrap(), super::served_channels(&flac, 6)), (flac.clone(), 6));
}
