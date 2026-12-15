use std::path::Path;

use super::model::Sheet;
use super::resolve::{embedded_file, split_files, tracks_of};
use super::sheet::{parse, parse_bytes};
use super::virtual_path::{build, is_virtual, is_virtual_path, parse as parse_path, real_path};

/// Une feuille telle qu'EAC l'écrit.
const EAC: &str = "REM GENRE \"Progressive Rock\"\r\nREM DATE 1975\r\nREM DISCID 4B0C6E05\r\nREM COMMENT \"ExactAudioCopy v1.3\"\r\nREM DISCNUMBER 2/3\r\nPERFORMER \"Orbite\"\r\nTITLE \"Longue face\"\r\nFILE \"Orbite - Longue face.wav\" WAVE\r\n  TRACK 01 AUDIO\r\n    TITLE \"Départ\"\r\n    PERFORMER \"Orbite\"\r\n    ISRC FRZ017500001\r\n    PREGAP 00:02:00\r\n    INDEX 01 00:00:00\r\n  TRACK 02 AUDIO\r\n    TITLE \"Le \"Grand\" Tour\"\r\n    PERFORMER \"Nadir\"\r\n    SONGWRITER \"A. Lune\"\r\n    REM REPLAYGAIN_TRACK_GAIN -6.20 dB\r\n    INDEX 00 13:30:10\r\n    INDEX 01 13:32:37\r\n  TRACK 03 AUDIO\r\n    TITLE \"Retour\"\r\n    INDEX 01 101:02:03\r\n";

fn names(list: &[&str]) -> Vec<String> {
    list.iter().map(|n| n.to_string()).collect()
}

/// Feuille minimale : un FILE, une piste par position.
fn simple(file: &str, starts: &[&str]) -> Sheet {
    let tracks: String = starts.iter().enumerate().map(|(i, s)| format!("  TRACK {:02} AUDIO\n    INDEX 01 {s}\n", i + 1)).collect();
    parse(&format!("FILE \"{file}\" WAVE\n{tracks}"))
}

#[test]
fn a_virtual_path_goes_both_ways() {
    let path = build("S:\\Musique\\Album.opus", 3);
    assert_eq!(path, "S:\\Musique\\Album.opus#cue/3");
    assert_eq!(parse_path(&path), Some(("S:\\Musique\\Album.opus", 3)));
    assert_eq!(real_path(&path), "S:\\Musique\\Album.opus");
    assert!(is_virtual(&path) && is_virtual_path(Path::new(&path)));
}

#[test]
fn only_the_exact_suffix_is_virtual() {
    for path in ["/m/Album.flac", "/m/a#cue/b.flac", "/m/a.flac#cue/", "/m/a.flac#cue/3a", "/m/a.flac#cue/+3", "/m/a.flac#cue/-1", "/m/a.flac#CUE/3", "/m/a.flac#cue/3/", "#cue/3", "/m/a.flac#cue/99999999999", ""] {
        assert!(!is_virtual(path), "{path}");
        assert_eq!(real_path(path), path);
    }
    // Un vrai dossier peut contenir le marqueur : seul le dernier compte.
    assert_eq!(parse_path("/m/x#cue/a.flac#cue/12"), Some(("/m/x#cue/a.flac", 12)));
}

#[test]
fn an_eac_sheet_is_read_whole() {
    let sheet = parse(EAC);
    assert_eq!(sheet.title.as_deref(), Some("Longue face"));
    assert_eq!(sheet.performer.as_deref(), Some("Orbite"));
    assert_eq!(sheet.date.as_deref(), Some("1975"));
    assert_eq!(sheet.genre.as_deref(), Some("Progressive Rock"));
    assert_eq!(sheet.comment.as_deref(), Some("ExactAudioCopy v1.3"));
    assert_eq!((sheet.disc_number, sheet.total_discs), (Some(2), Some(3)));
    assert_eq!(sheet.files, ["Orbite - Longue face.wav"]);

    let [a, b, c] = &sheet.tracks[..] else { panic!("trois pistes") };
    assert_eq!((a.number, a.isrc.as_deref(), a.pregap, a.index1), (1, Some("FRZ017500001"), Some(150), Some(0)));
    assert_eq!(b.title.as_deref(), Some("Le \"Grand\" Tour"));
    assert_eq!((b.performer.as_deref(), b.songwriter.as_deref()), (Some("Nadir"), Some("A. Lune")));
    assert_eq!((b.index0, b.index1), (Some((13 * 60 + 30) * 75 + 10), Some((13 * 60 + 32) * 75 + 37)));
    // Au-delà de 99 minutes.
    assert_eq!(c.index1, Some((101 * 60 + 2) * 75 + 3));
    assert_eq!(c.performer, None);
}

#[test]
fn tracks_go_from_index_01_to_the_next_one() {
    let tracks = tracks_of(&parse(EAC), 0, 6200.0).unwrap();
    assert_eq!(tracks.iter().map(|t| (t.number, t.start, t.end)).collect::<Vec<_>>(), [(1, 0, Some(60937)), (2, 60937, Some(454653)), (3, 454653, None)]);
    assert!((tracks[0].duration - 60937.0 / 75.0).abs() < 1e-6);
    assert!((tracks[2].duration - (6200.0 - 454653.0 / 75.0)).abs() < 1e-6, "la dernière va au bout du fichier");
}

#[test]
fn values_may_come_without_quotes_or_in_lower_case() {
    let sheet = parse("title Longue face\nperformer Orbite\nfile Longue face.ape WAVE\ntrack 1 audio\ntitle Départ\nindex 1 00:00:00\ntrack 2 audio\ntitle \"\"\nindex 1 1:0:0\n");
    assert_eq!((sheet.title.as_deref(), sheet.performer.as_deref()), (Some("Longue face"), Some("Orbite")));
    assert_eq!(sheet.files, ["Longue face.ape"]);
    assert_eq!(sheet.tracks[0].title.as_deref(), Some("Départ"));
    assert_eq!((sheet.tracks[1].title.as_deref(), sheet.tracks[1].index1), (None, Some(4500)));
}

#[test]
fn every_usual_encoding_is_read() {
    let text = "TITLE \"Été\"\nFILE \"Été.wav\" WAVE\n  TRACK 01 AUDIO\n    TITLE \"Déjà là\"\n    INDEX 01 00:00:00\n";
    let mut with_bom = vec![0xEF, 0xBB, 0xBF];
    with_bom.extend(text.as_bytes());
    let utf16: Vec<u8> = [0xFF, 0xFE].into_iter().chain(text.encode_utf16().flat_map(u16::to_le_bytes)).collect();
    let latin: Vec<u8> = text.chars().map(|c| c as u8).collect();
    for bytes in [text.as_bytes().to_vec(), with_bom, utf16, latin] {
        let sheet = parse_bytes(&bytes);
        assert_eq!((sheet.title.as_deref(), sheet.tracks[0].title.as_deref()), (Some("Été"), Some("Déjà là")));
        assert_eq!(sheet.files, ["Été.wav"]);
    }

    let russian = "PERFORMER \"Кино\"\nTITLE \"Группа крови\"\nFILE \"Кино.wav\" WAVE\n  TRACK 01 AUDIO\n    TITLE \"Закрой за мной дверь\"\n    INDEX 01 00:00:00\n";
    let sheet = parse_bytes(&encoding_rs::WINDOWS_1251.encode(russian).0);
    assert_eq!((sheet.performer.as_deref(), sheet.title.as_deref()), (Some("Кино"), Some("Группа крови")));
    assert_eq!(sheet.tracks[0].title.as_deref(), Some("Закрой за мной дверь"));
}

#[test]
fn a_broken_sheet_gives_no_track() {
    assert!(tracks_of(&simple("a.wav", &["00:00:00"]), 0, 600.0).is_none(), "une seule piste");
    assert!(tracks_of(&simple("a.wav", &["00:00:00", "03:00:00", "02:00:00"]), 0, 600.0).is_none(), "positions en désordre");
    assert!(tracks_of(&simple("a.wav", &["00:00:00", "00:00:00"]), 0, 600.0).is_none(), "positions égales");
    assert!(tracks_of(&simple("a.wav", &["00:00:00", "10:00:00"]), 0, 600.0).is_none(), "début à la fin du fichier");
    assert!(tracks_of(&simple("a.wav", &["00:00:00", "00:75:00"]), 0, 600.0).is_none(), "75 secondes");
    assert!(tracks_of(&simple("a.wav", &["00:00:00", "00:10:75"]), 0, 600.0).is_none(), "75 trames");
    assert!(tracks_of(&simple("a.wav", &["00:00:00", "bientôt"]), 0, 600.0).is_none());
    let twice = parse("FILE \"a.wav\" WAVE\nTRACK 01 AUDIO\nINDEX 01 00:00:00\nTRACK 01 AUDIO\nINDEX 01 01:00:00\n");
    assert!(tracks_of(&twice, 0, 600.0).is_none(), "même numéro deux fois");
    for text in ["", "\u{feff}", "INDEX 01 00:00:00\nISRC X\nPREGAP 00:00:00", "n'importe quoi\n\0\0"] {
        assert!(tracks_of(&parse(text), 0, 600.0).is_none());
        assert!(split_files(&parse(text), "a.cue", &names(&["a.flac"])).is_empty());
    }
}

#[test]
fn data_tracks_are_skipped_but_still_end_the_previous_one() {
    let sheet = parse("FILE \"a.bin\" BINARY\nTRACK 01 AUDIO\nINDEX 01 00:00:00\nTRACK 02 AUDIO\nINDEX 01 02:00:00\nTRACK 03 MODE1/2352\nINDEX 01 04:00:00\n");
    let tracks = tracks_of(&sheet, 0, 600.0).unwrap();
    assert_eq!(tracks.iter().map(|t| (t.number, t.end)).collect::<Vec<_>>(), [(1, Some(9000)), (2, Some(18000))]);
}

#[test]
fn the_audio_file_is_found_under_another_extension_or_case() {
    let sheet = simple("Album.wav", &["00:00:00", "01:00:00"]);
    let found = |cue: &str, audio: &[&str]| split_files(&sheet, cue, &names(audio)).into_iter().map(|(_, n)| n).collect::<Vec<_>>();
    assert_eq!(found("x.cue", &["Album.flac", "Album.wav"]), ["Album.wav"], "le nom exact d'abord");
    assert_eq!(found("x.cue", &["ALBUM.WAV"]), ["ALBUM.WAV"]);
    assert_eq!(found("x.cue", &["autre.flac", "album.flac"]), ["album.flac"]);
    assert_eq!(found("Renommé.cue", &["renommé.opus", "bonus.opus"]), ["renommé.opus"], "à défaut, l'audio du même nom que la feuille");
    assert!(found("x.cue", &["bonus.opus"]).is_empty());
    let full = simple("C:\\Rips\\Album.wav", &["00:00:00", "01:00:00"]);
    assert_eq!(split_files(&full, "x.cue", &names(&["Album.wav"])), [(0, "Album.wav".to_string())]);
}

#[test]
fn one_file_per_track_is_left_alone() {
    let sheet = parse("FILE \"01.wav\" WAVE\nTRACK 01 AUDIO\nINDEX 01 00:00:00\nTRACK 02 AUDIO\nINDEX 00 03:58:00\nFILE \"02.wav\" WAVE\nINDEX 01 00:00:00\nFILE \"03.wav\" WAVE\nTRACK 03 AUDIO\nINDEX 01 00:00:00\n");
    assert_eq!(sheet.tracks.iter().map(|t| t.file).collect::<Vec<_>>(), [0, 1, 2], "l'INDEX 01 décide du fichier");
    assert!(split_files(&sheet, "Album.cue", &names(&["01.flac", "02.flac", "03.flac", "Album.flac"])).is_empty());
    assert_eq!(embedded_file(&sheet), None);
}

#[test]
fn a_sheet_may_cut_two_files() {
    let sheet = parse("FILE \"A.wav\" WAVE\nTRACK 01 AUDIO\nINDEX 01 00:00:00\nTRACK 02 AUDIO\nINDEX 01 05:00:00\nFILE \"B.wav\" WAVE\nTRACK 03 AUDIO\nINDEX 01 00:00:00\nTRACK 04 AUDIO\nINDEX 01 04:00:00\n");
    assert_eq!(split_files(&sheet, "Album.cue", &names(&["A.flac", "B.flac"])), [(0, "A.flac".to_string()), (1, "B.flac".to_string())]);
    let side_b = tracks_of(&sheet, 1, 600.0).unwrap();
    assert_eq!(side_b.iter().map(|t| (t.number, t.start, t.end)).collect::<Vec<_>>(), [(3, 0, Some(18000)), (4, 18000, None)]);
}
