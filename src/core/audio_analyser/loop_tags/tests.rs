use super::*;
use crate::core::audio_metadata::test_mp3::{apev2, audio_frames, id3v2};

fn pairs(pairs: &[(&str, &str)]) -> LoopPoints {
    from_pairs(pairs.iter().copied(), 1000.)
}

fn points(start: Option<f64>, end: Option<f64>) -> LoopPoints {
    LoopPoints { start, end }
}

fn read_bytes(name: &str, content: &[u8]) -> LoopPoints {
    let dir = std::env::temp_dir().join(format!("rustmusic-loop-tags-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(name);
    std::fs::write(&path, content).unwrap();
    let found = read(&path);
    let _ = std::fs::remove_file(&path);
    found
}

#[test]
fn names_are_read_whatever_their_case_and_separators() {
    let expected = points(Some(12.5), Some(98.));
    assert_eq!(pairs(&[("LOOPSTART", "12500"), ("LOOPLENGTH", "85500")]), expected);
    assert_eq!(pairs(&[("loop_start", "12500"), ("Loop-End", " 98000 ")]), expected);
    assert_eq!(pairs(&[("Loop Start", "12500"), ("LOOP LENGTH", "85500"), ("Title", "Overworld")]), expected);
}

#[test]
fn the_length_wins_over_the_end() {
    assert_eq!(pairs(&[("LOOPEND", "50000"), ("LOOPSTART", "1000"), ("LOOPLENGTH", "4000")]), points(Some(1.), Some(5.)));
    assert_eq!(pairs(&[("LOOPEND", "50000"), ("LOOPSTART", "1000"), ("LOOPLENGTH", "?")]), points(Some(1.), Some(50.)));
}

#[test]
fn a_single_point_is_enough() {
    assert_eq!(pairs(&[("LOOPSTART", "1000")]), points(Some(1.), None));
    assert_eq!(pairs(&[("LOOPEND", "9000")]), points(None, Some(9.)));
    assert_eq!(pairs(&[]), LoopPoints::default());
}

#[test]
fn absurd_values_are_ignored() {
    for wrong in [
        [("LOOPSTART", "abc"), ("LOOPEND", "9000")],
        [("LOOPSTART", "-5"), ("LOOPLENGTH", "9000")],
        [("LOOPSTART", "9000"), ("LOOPEND", "1000")],
        [("LOOPSTART", "9000"), ("LOOPLENGTH", "0")],
        [("LOOPSTART", "9000"), ("LOOPEND", "")],
        [("LOOPSTART", "9000"), ("LOOPLENGTH", "18446744073709551615")],
    ] {
        assert_eq!(pairs(&wrong), LoopPoints::default(), "{wrong:?}");
    }
    assert_eq!(from_pairs([("LOOPSTART", "1000")].into_iter(), 0.), LoopPoints::default());
}

/// 44 100 Hz : les échantillons du tag redonnent exactement les mêmes.
#[test]
fn an_mp3_carries_them_in_id3_or_ape() {
    let expected = points(Some(8820. / 44100.), Some(26460. / 44100.));
    let id3 = id3v2(&[("TIT2", "Boss"), ("TXXX", "LOOPSTART\u{0}8820"), ("TXXX", "LOOPLENGTH\u{0}17640")]);
    assert_eq!(read_bytes("id3.mp3", &[id3, audio_frames()].concat()), expected);
    let ape = apev2(&[("Title", "Boss"), ("LoopStart", "8820"), ("LoopEnd", "26460")]);
    assert_eq!(read_bytes("ape.mp3", &[audio_frames(), ape].concat()), expected);
}

#[test]
fn a_flac_carries_them_in_its_comments() {
    let data = include_bytes!("../../../../tests/fixtures/flac16.flac");
    let mut comments = 0u32.to_le_bytes().to_vec();
    let fields = ["LOOPSTART=1000", "LOOPLENGTH=2000"];
    comments.extend((fields.len() as u32).to_le_bytes());
    for field in fields {
        comments.extend((field.len() as u32).to_le_bytes());
        comments.extend_from_slice(field.as_bytes());
    }
    // `fLaC`, STREAMINFO, ces commentaires, puis l'audio.
    let mut at = 4;
    while data[at] & 0x80 == 0 {
        at += 4 + u32::from_be_bytes([0, data[at + 1], data[at + 2], data[at + 3]]) as usize;
    }
    at += 4 + u32::from_be_bytes([0, data[at + 1], data[at + 2], data[at + 3]]) as usize;
    let mut file = data[..42].to_vec();
    file[4] &= 0x7F;
    file.push(0x84);
    file.extend_from_slice(&(comments.len() as u32).to_be_bytes()[1..]);
    file.extend(comments);
    file.extend_from_slice(&data[at..]);
    let rate = f64::from(u32::from_be_bytes([0, data[18], data[19], data[20]]) >> 4);
    assert_eq!(read_bytes("boss.flac", &file), points(Some(1000. / rate), Some(3000. / rate)));
    assert_eq!(read_bytes("sans.flac", data), LoopPoints::default());
}

#[test]
fn an_mp4_carries_them_in_free_items() {
    let mut data = include_bytes!("../../../../tests/fixtures/alac16.m4a").to_vec();
    let atom = |kind: &[u8], body: &[u8]| [&(body.len() as u32 + 8).to_be_bytes()[..], kind, body].concat();
    let item = |name: &str, value: &str| {
        let parts = [
            atom(b"mean", &[&[0; 4][..], b"com.apple.iTunes"].concat()),
            atom(b"name", &[&[0; 4][..], name.as_bytes()].concat()),
            atom(b"data", &[&1u32.to_be_bytes()[..], &[0; 4], value.as_bytes()].concat()),
        ];
        atom(b"----", &parts.concat())
    };
    let extra = [item("LOOPSTART", "4410"), item("loopend", "13230")].concat();
    // `ilst` finit le fichier : les éléments vont au bout, ses parents grandissent.
    for kind in [b"moov", b"udta", b"meta", b"ilst"] {
        let at = data.windows(4).rposition(|w| w == kind).unwrap() - 4;
        let size = u32::from_be_bytes(data[at..at + 4].try_into().unwrap());
        assert_eq!(at + size as usize, data.len(), "{}", String::from_utf8_lossy(kind));
        data[at..at + 4].copy_from_slice(&(size + extra.len() as u32).to_be_bytes());
    }
    data.extend(extra);
    assert_eq!(read_bytes("boss.m4a", &data), points(Some(4410. / 44100.), Some(13230. / 44100.)));
}

#[test]
fn an_unreachable_file_or_a_cue_track_has_none() {
    assert_eq!(read(Path::new("/nulle/part.flac")), LoopPoints::default());
    assert_eq!(read(Path::new("/nulle/part.flac#cue/2")), LoopPoints::default());
    assert_eq!(read(Path::new("remote://7/al/s1")), LoopPoints::default());
}
