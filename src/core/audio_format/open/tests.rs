use std::io::Cursor;

use symphonia::core::formats::probe::Hint;

use super::*;

const RATE: f64 = 44_100.0;

fn open_bytes(bytes: Vec<u8>, ext: &str) -> Box<dyn FormatReader> {
    let mut hint = Hint::new();
    hint.with_extension(ext);
    open(Box::new(Cursor::new(bytes)), &hint).unwrap()
}

/// Durée annoncée, puis celle des paquets réellement rendus.
fn seconds(reader: &mut dyn FormatReader) -> (f64, f64) {
    let announced = reader.tracks()[0].num_frames.unwrap_or(0) as f64 / RATE;
    let mut samples = 0;
    while let Ok(Some(packet)) = reader.next_packet() {
        samples += packet.dur.get();
    }
    (announced, samples as f64 / RATE)
}

/// Trames MPEG-1 couche III muettes, en 44,1 kHz stéréo, au débit d'indice `bitrate`.
fn frames(count: usize, bitrate: u8) -> Vec<u8> {
    let kbps = [0, 32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320][bitrate as usize];
    let mut frame = vec![0; 144_000 * kbps / 44_100];
    frame[..4].copy_from_slice(&[0xFF, 0xFB, bitrate << 4, 0]);
    frame.repeat(count)
}

/// Trame d'index : drapeaux, puis les champs donnés.
fn index(flags: u32, fields: &[u32]) -> Vec<u8> {
    let mut frame = frames(1, 9);
    frame[36..40].copy_from_slice(b"Xing");
    frame[40..44].copy_from_slice(&flags.to_be_bytes());
    for (i, field) in fields.iter().enumerate() {
        frame[44 + i * 4..48 + i * 4].copy_from_slice(&field.to_be_bytes());
    }
    frame
}

const FRAME: f64 = 1152.0 / RATE;

#[test]
fn an_mp3_index_left_by_another_file_does_not_cut_the_track() {
    let first = frames(38, 9);
    let mut bytes = index(3, &[38, first.len() as u32]);
    bytes.extend(first);
    bytes.extend(index(3, &[3000, 0]));
    bytes.extend(frames(3000, 9));
    let (announced, played) = seconds(&mut *open_bytes(bytes, "mp3"));
    assert!((announced - 3039.0 * FRAME).abs() < 0.2, "durée annoncée : {announced}");
    assert!((played - 3038.0 * FRAME).abs() < 0.2, "son rendu : {played}");
}

#[test]
fn an_empty_mp3_index_is_measured() {
    for index in [index(1, &[0]), index(3, &[0, 0]), index(0, &[])] {
        let bytes = [index, frames(2000, 5)].concat();
        let (announced, played) = seconds(&mut *open_bytes(bytes, "mp3"));
        assert!((announced - 2000.0 * FRAME).abs() < 0.2, "durée annoncée : {announced}");
        assert!((played - 2000.0 * FRAME).abs() < 0.1, "son rendu : {played}");
    }
}

#[test]
fn a_right_mp3_index_is_kept() {
    let sound = frames(500, 9);
    let index = index(3, &[500, sound.len() as u32 + 417]);
    let mut source = Cursor::new([index, sound].concat());
    let len = source.get_ref().len() as u64;
    assert!(length::repair(&mut source, len).is_none());
}

/// Débit variable sans index : la durée vient de tout le fichier, et un saut tombe au bon endroit.
#[test]
fn a_variable_mp3_without_index_is_measured_and_sought() {
    // 60 s à 32 kbit/s puis 60 s à 320 : les premières trames ne disent rien du reste.
    let half = (60.0 / FRAME) as usize;
    let bytes = [frames(half, 1), frames(half, 14)].concat();
    let boundary = frames(half, 1).len();
    let mut reader = open_bytes(bytes.clone(), "mp3");
    let (announced, played) = seconds(&mut *reader);
    assert!((announced - 120.0).abs() < 0.5, "durée annoncée : {announced}");
    assert!((played - 120.0).abs() < 0.5, "son rendu : {played}");

    let seek = |reader: &mut dyn FormatReader, secs: f64| {
        let to = SeekTo::Timestamp { ts: Timestamp::new((secs * RATE) as i64), track_id: 0 };
        let at = reader.seek(SeekMode::Coarse, to).unwrap().actual_ts.get() as f64 / RATE;
        (at, reader.next_packet().unwrap().unwrap())
    };
    let mut reader = open_bytes(bytes, "mp3");
    let (at, packet) = seek(&mut *reader, 50.0);
    assert!((at - 50.0).abs() < 2.0 && at <= 50.0, "arrivée à {at}");
    assert_eq!(packet.data.len(), 104, "saut à 50 s hors de la première moitié ({boundary})");
    let rest = seconds(&mut *reader).1;
    assert!((rest - 70.0).abs() < 2.0, "reste {rest} s après 50 s");
    // Au-delà de la fin : jamais plus loin qu'elle.
    let last = SeekTo::Timestamp { ts: Timestamp::new((500.0 * RATE) as i64), track_id: 0 };
    assert!(!matches!(reader.seek(SeekMode::Accurate, last), Ok(s) if s.actual_ts.get() as f64 / RATE > 120.5));
    assert!(seek(&mut *reader, 118.0).0 > 115.0);
}

fn wav(riff: u32, data: u32, frames: usize) -> Vec<u8> {
    let mut v = b"RIFF".to_vec();
    v.extend(riff.to_le_bytes());
    v.extend(b"WAVEfmt \x10\0\0\0\x01\0\x02\0");
    v.extend(44_100u32.to_le_bytes());
    v.extend(176_400u32.to_le_bytes());
    v.extend(b"\x04\0\x10\0data");
    v.extend(data.to_le_bytes());
    v.resize(44 + frames * 4, 1);
    v
}

#[test]
fn a_streamed_wav_gets_its_real_size() {
    for (riff, data) in [(0, 0), (u32::MAX, u32::MAX), (36, 0), (u32::MAX, 0)] {
        let (announced, played) = seconds(&mut *open_bytes(wav(riff, data, 88_200), "wav"));
        assert_eq!((announced, played), (2.0, 2.0), "tailles {riff:#x} et {data:#x}");
    }
}

/// RF64 : la taille est dans son propre bloc.
#[test]
fn an_rf64_file_is_read() {
    let plain = wav(u32::MAX, u32::MAX, 44_100);
    let mut v = b"RF64\xff\xff\xff\xffWAVEds64\x1c\0\0\0".to_vec();
    for n in [plain.len() as u64 + 28, 176_400, 44_100] {
        v.extend(n.to_le_bytes());
    }
    v.extend([0; 4]);
    v.extend(&plain[12..]);
    v.extend(b"LIST\x04\0\0\0INFO");
    assert_eq!(seconds(&mut *open_bytes(v, "wav")), (1.0, 1.0));
}

/// FLAC muet : `count` trames de 4096 échantillons, `total` annoncé dans l'en-tête.
fn flac(count: u32, total: u64) -> Vec<u8> {
    let mut v = b"fLaC\x80\0\0\x22\x10\0\x10\0\0\0\0\0\0\0".to_vec();
    v.extend((44_100u64 << 44 | 1 << 41 | 15 << 36 | total).to_be_bytes());
    v.extend([0; 16]);
    for n in 0..count {
        let mut frame = vec![0xFF, 0xF8, 0xC9, 0x18];
        match n {
            0..0x80 => frame.push(n as u8),
            _ => frame.extend([0xC0 | (n >> 6) as u8, 0x80 | (n & 0x3F) as u8]),
        }
        frame.push(length::flac::crc8(&frame));
        frame.extend([0; 6]);
        frame.extend(length::flac::crc16(&frame).to_be_bytes());
        v.extend(frame);
    }
    v
}

#[test]
fn a_streamed_flac_gets_its_real_length() {
    for count in [1, 300] {
        let (announced, played) = seconds(&mut *open_bytes(flac(count, 0), "flac"));
        let expected = f64::from(count) * 4096.0 / RATE;
        assert!((announced - expected).abs() < 1e-6 && (played - expected).abs() < 1e-6, "{announced} et {played} pour {expected}");
    }
    let mut whole = Cursor::new(flac(300, 300 * 4096));
    let len = whole.get_ref().len() as u64;
    assert!(length::repair(&mut whole, len).is_none());
}

fn mp4_box(kind: &[u8; 4], parts: &[&[u8]]) -> Vec<u8> {
    let body = parts.concat();
    [&(body.len() as u32 + 8).to_be_bytes(), &kind[..], &body].concat()
}

fn words(values: &[u32]) -> Vec<u8> {
    values.iter().flat_map(|v| v.to_be_bytes()).collect()
}

/// Un fragment de 100 blocs de 1024, qui commence à `start`.
fn fragment(start: u32) -> Vec<u8> {
    let run = mp4_box(b"trun", &[&words(&[1, 100, 0])]);
    let traf = mp4_box(b"traf", &[&mp4_box(b"tfhd", &[&words(&[0x2_0008, 1, 1024])]), &mp4_box(b"tfdt", &[&words(&[0, start])]), &run]);
    [mp4_box(b"moof", &[&mp4_box(b"mfhd", &[&words(&[0, 1])]), &traf]), mp4_box(b"mdat", &[&[7; 5000]])].concat()
}

fn mp4_head() -> Vec<u8> {
    let track = mp4_box(b"trak", &[
        &mp4_box(b"tkhd", &[&words(&[7, 0, 0, 1, 0, 0])]),
        &mp4_box(b"mdia", &[&mp4_box(b"mdhd", &[&words(&[0, 0, 0, 44_100, 0, 0])]), &mp4_box(b"hdlr", &[&words(&[0, 0]), b"soun"])]),
    ]);
    let moov = mp4_box(b"moov", &[&track, &mp4_box(b"mvex", &[&mp4_box(b"trex", &[&words(&[0, 1, 1, 1024, 0, 0])])])]);
    [mp4_box(b"ftyp", &[b"iso5\0\0\0\0"]), moov].concat()
}

/// Index d'un seul fragment, comme en écrit un encodeur DASH devant chacun.
fn sidx(size: u32) -> Vec<u8> {
    mp4_box(b"sidx", &[&words(&[0, 1, 44_100, 0, 0, 1, size, 102_400, 0])])
}

#[test]
fn a_fragmented_mp4_lasts_until_its_last_fragment() {
    let length = |bytes: Vec<u8>| {
        let len = bytes.len() as u64;
        length::repair(&mut Cursor::new(bytes), len).and_then(|r| r.seconds.map(|s| (s, r.patches.len())))
    };
    let body: Vec<u8> = (0..60).flat_map(|i| fragment(i * 102_400)).collect();
    let expected = 60.0 * 102_400.0 / RATE;
    assert_eq!(length([mp4_head(), body.clone()].concat()), Some((expected, 0)), "aucune durée annoncée");
    let partial = [mp4_head(), sidx(5140), body.clone()].concat();
    assert_eq!(length(partial), Some((expected, 1)), "index du premier fragment seulement");
    let whole = [mp4_head(), sidx(body.len() as u32), body].concat();
    assert_eq!(length(whole), None, "un index complet suffit");
}

#[test]
fn the_curve_goes_both_ways() {
    let curve = Curve(vec![0.0, 0.1, 0.1, 0.7, 1.0]);
    for time in [0.0, 0.05, 0.3, 0.7, 0.95, 1.0] {
        assert!((curve.time(curve.place(time)) - time).abs() < 1e-9, "{time}");
    }
}
