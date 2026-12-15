use std::path::{Path, PathBuf};

use super::{open, prune, servable};
use crate::core::cue::passage::{self, Passage};

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("fixtures").join(name)
}

fn served(name: &str, number: u32, start: u64, end: Option<u64>) -> PathBuf {
    let track = PathBuf::from(crate::core::cue::virtual_path::build(fixture(name).to_str().unwrap(), number));
    passage::register(&track, Passage { start, end, ..Passage::default() });
    servable(&track).unwrap()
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
        let reader = open(&file, &Passage::default()).unwrap();
        use symphonia::core::formats::FormatReader;
        assert_eq!(reader.tracks()[0].num_frames, Some((6 * rate / 75) as u64));
        // Redemandé : le même fichier, pas une seconde écriture.
        assert_eq!(served(name, number, 3, Some(9)), file);
        assert_ne!(served(name, number, 3, Some(10)), file);
    }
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

#[test]
fn a_dsd_extract_stays_dsd_bit_for_bit() {
    const FRAME: usize = 4704;
    let dir = std::env::temp_dir().join(format!("rustmusic-cue-dsf-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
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

    use crate::core::audio_decoder::dsd::{dsd_container::DsdContainerReader, dsf_decoder::DsfDecoder};
    let mut reader = DsfDecoder::open(&file).unwrap();
    assert_eq!((reader.sample_rate(), reader.channel_count()), (2_822_400, 2));
    assert!((reader.duration_seconds() - 8.0 / 75.0).abs() < 1e-9);
    let mut out = [Vec::new(), Vec::new()];
    while let Some(blocks) = reader.read_next_blocks().unwrap() {
        for (all, block) in out.iter_mut().zip(blocks) {
            all.extend(block);
        }
    }
    for (all, channel) in out.iter().zip(&channels) {
        assert!(all[..FRAME * 8] == channel[FRAME * 3..FRAME * 11], "extrait altéré");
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
