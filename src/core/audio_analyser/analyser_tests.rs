use std::path::PathBuf;

use super::{AudioAnalyser, ARTISTS_TAG};
use crate::core::audio_metadata::test_mp3::audio_frames;
use crate::entity::audio::audio_file::AudioFile;
use crate::entity::audio::audio_tags::ImageType;

/// Frame ID3v2.3 (taille ordinaire) ou 2.4 (synchsafe).
fn frame(version: u8, id: &str, body: &[u8]) -> Vec<u8> {
    let size = body.len();
    let mut out = id.as_bytes().to_vec();
    out.extend(if version == 4 { [21, 14, 7, 0].map(|s| (size >> s) as u8 & 0x7F) } else { (size as u32).to_be_bytes() });
    out.extend([0, 0]);
    out.extend_from_slice(body);
    out
}

fn text(version: u8, id: &str, value: &str) -> Vec<u8> {
    frame(version, id, &[&[3u8][..], value.as_bytes()].concat())
}

fn tag(version: u8, frames: &[Vec<u8>]) -> Vec<u8> {
    let body = frames.concat();
    let mut out = vec![b'I', b'D', b'3', version, 0, 0];
    out.extend([21, 14, 7, 0].map(|s| (body.len() >> s) as u8 & 0x7F));
    out.extend(body);
    out
}

struct Mp3(PathBuf);

impl Mp3 {
    fn new(name: &str, id3: Vec<u8>) -> Self {
        let dir = std::env::temp_dir().join(format!("rustmusic-analyse-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("morceau.mp3");
        std::fs::write(&path, [id3, audio_frames()].concat()).unwrap();
        Self(path)
    }

    fn read(&self) -> AudioFile {
        AudioAnalyser::analyse_audio_file(&self.0).unwrap()
    }
}

impl Drop for Mp3 {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(self.0.parent().unwrap());
    }
}

/// Picard en ID3v2.3 : TDAT « 2802 » (28 février) n'est pas l'année (#99).
#[test]
fn tdat_and_tyer_give_the_year_in_any_order() {
    for (name, frames) in [("tdat-tyer", [text(3, "TDAT", "2802"), text(3, "TYER", "1983")]), ("tyer-tdat", [text(3, "TYER", "1983"), text(3, "TDAT", "2802")])] {
        assert_eq!(Mp3::new(name, tag(3, &frames)).read().tags.year.as_deref(), Some("1983"), "{name}");
    }
}

#[test]
fn tdat_alone_gives_no_year() {
    assert_eq!(Mp3::new("tdat", tag(3, &[text(3, "TDAT", "2802")])).read().tags.year, None);
}

#[test]
fn a_full_date_gives_its_year() {
    assert_eq!(Mp3::new("tdrc", tag(4, &[text(4, "TDRC", "1983-02-28")])).read().tags.year.as_deref(), Some("1983"));
}

#[test]
fn artists_tag_gives_one_entry_per_name() {
    let artists = frame(4, "TXXX", b"\x03ARTISTS\0Chris Brown\0Nicki Minaj");
    let file = Mp3::new("artists", tag(4, &[text(4, "TPE1", "Chris Brown/Nicki Minaj"), artists]));
    let tags = file.read().tags;
    let names: Vec<&str> = tags.custom_tags.iter().filter(|(k, _)| k == ARTISTS_TAG).map(|(_, v)| v.as_str()).collect();
    assert_eq!(names, ["Chris Brown", "Nicki Minaj"]);
    assert_eq!(tags.artist.as_deref(), Some("Chris Brown/Nicki Minaj"));
}

#[test]
fn popm_becomes_half_stars_and_is_not_a_free_tag() {
    // 196 = 4 étoiles chez Windows Media Player.
    let file = Mp3::new("popm", tag(4, &[text(4, "TIT2", "Titre"), frame(4, "POPM", b"Windows Media Player 9 Series\0\xC4")]));
    let tags = file.read().tags;
    assert_eq!(tags.rating, Some(4.0));
    assert!(tags.custom_tags.iter().all(|(k, _)| !k.starts_with("POPM")), "{:?}", tags.custom_tags);
}

#[test]
fn an_embedded_cue_sheet_leaves_the_free_tags() {
    let sheet = "FILE \"a.mp3\" MP3\n  TRACK 01 AUDIO\n    INDEX 01 00:00:00";
    let cue = frame(4, "TXXX", &[&b"\x03CUESHEET\0"[..], sheet.as_bytes()].concat());
    let audio = Mp3::new("cue", tag(4, &[text(4, "TIT2", "Album"), cue])).read();
    assert_eq!(audio.cue_sheet.as_deref(), Some(sheet));
    assert!(audio.tags.custom_tags.iter().all(|(k, _)| !k.eq_ignore_ascii_case("CUESHEET")));
}

#[test]
fn a_windows_1251_title_is_repaired() {
    // « Кино » écrit en Windows-1251 sous l'étiquette ISO-8859-1.
    let title = frame(3, "TIT2", &[0, 0xCA, 0xE8, 0xED, 0xEE]);
    let artist = frame(3, "TPE1", &[0, 0xC3, 0xF0, 0xF3, 0xEF, 0xEF, 0xE0]);
    let tags = Mp3::new("cp1251", tag(3, &[title, artist])).read().tags;
    assert_eq!((tags.title.as_deref(), tags.artist.as_deref()), (Some("Кино"), Some("Группа")));
}

#[test]
fn every_image_for_the_editor_only_the_cover_for_the_scan() {
    let apic = |kind: u8, data: &[u8]| frame(4, "APIC", &[&b"\x00image/jpeg\0"[..], &[kind, 0], data].concat());
    let cover = b"\xFF\xD8\xFFPOCHETTE";
    let file = Mp3::new("images", tag(4, &[apic(5, b"\xFF\xD8\xFFLIVRET"), apic(3, cover)]));
    let all = file.read().tags.attached_images;
    assert_eq!(all.len(), 2);
    assert!(matches!(all[0].image_type, Some(ImageType::LeafletPage)));
    assert!(all[1].image_src.starts_with("data:image/jpeg;base64,"));
    let scan = AudioAnalyser::analyse_for_import(&file.0).unwrap().tags.attached_images;
    assert_eq!(scan.len(), 1);
    assert_eq!((scan[0].image_data.as_slice(), scan[0].image_src.as_str()), (&cover[..], ""));
}

/// Du texte rangé à la place d'une image (#137) : la suivante, sinon la pochette du dossier.
#[test]
fn a_picture_that_is_not_an_image_leaves_its_place() {
    let apic = |kind: u8, data: &[u8]| frame(4, "APIC", &[&b"\x00image/jpeg\0"[..], &[kind, 0], data].concat());
    let image_of = |file: &Mp3| AudioAnalyser::analyse_for_scan(&file.0).unwrap().tags.attached_images.pop().map(|image| image.image_data);
    let leaflet = b"\xFF\xD8\xFFLIVRET";
    assert_eq!(image_of(&Mp3::new("image-suivante", tag(4, &[apic(3, b"Rip"), apic(5, leaflet)]))).as_deref(), Some(&leaflet[..]));
    let file = Mp3::new("image-dossier", tag(4, &[apic(3, b"Rip")]));
    assert_eq!(image_of(&file), None);
    std::fs::write(file.0.with_file_name("cover.jpg"), b"\xFF\xD8\xFFDOSSIER").unwrap();
    assert_eq!(image_of(&file).as_deref(), Some(&b"\xFF\xD8\xFFDOSSIER"[..]));
}

#[test]
fn mp3_keeps_the_nominal_header_bitrate() {
    // Trames MPEG-1 Layer III à 128 kb/s.
    let audio = Mp3::new("bitrate", tag(4, &[text(4, "TIT2", "Titre")])).read();
    assert_eq!((format!("{:?}", audio.audio_format).as_str(), audio.bitrate), ("MP3", 128));
}

#[test]
fn embedded_cue_sheets_of_the_fixtures_are_read() {
    let fixtures = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    for file in ["flac_cuesheet.flac", "opus_cuesheet.opus"] {
        let audio = AudioAnalyser::analyse_for_import(&fixtures.join(file)).unwrap();
        assert!(audio.cue_sheet.as_deref().is_some_and(|s| s.contains("TRACK")), "{file}");
    }
}

/// Relu par karbon-audio : Replay Gain dans les tags libres sous son nom, label dans `publisher`.
#[test]
fn replay_gain_and_label_of_a_reread_mp3() {
    let gain = frame(4, "TXXX", b"\x03REPLAYGAIN_TRACK_GAIN\0-7.25 dB");
    let peak = frame(4, "TXXX", b"\x03replaygain_track_peak\00.95");
    let tags = Mp3::new("rg", tag(4, &[text(4, "TPUB", "Sub Pop"), gain, peak])).read().tags;
    let gain = |name: &str| tags.custom_tags.iter().find(|(key, _)| crate::helper::library::tag_alias::canonical(key) == name).map(|(_, value)| value.as_str());
    assert_eq!((gain("REPLAYGAIN_TRACK_GAIN"), gain("REPLAYGAIN_TRACK_PEAK")), (Some("-7.25 dB"), Some("0.95")), "{:?}", tags.custom_tags);
    assert_eq!(tags.publisher.as_deref(), Some("Sub Pop"));
    let json = serde_json::to_value(&tags).unwrap();
    assert_eq!(crate::helper::library::tag_alias::read(&json, "custom:Label").as_deref(), Some("Sub Pop"));
}

/// Les formats ajoutés en 0.6 : nom, profondeur (0 : avec perte), canaux, durée et tags.
#[test]
fn formats_added_in_0_6_are_analysed() {
    let fixtures = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    for (file, format, bits, channels, tagged) in [
        ("ape16.ape", "APE", 16, 2, false),
        ("wavpack32.wv", "WavPack", 32, 2, true),
        ("tta16.tta", "TTA", 16, 2, true),
        ("musepack.mpc", "Musepack", 0, 2, false),
        ("wma.wma", "WMA", 0, 2, true),
        ("dts51.dts", "DTS", 0, 6, false),
        ("ac3_51.ac3", "AC3", 0, 6, false),
        ("eac3.eac3", "EAC3", 0, 2, false),
    ] {
        let audio = AudioAnalyser::analyse_for_import(&fixtures.join(file)).unwrap();
        assert_eq!((format!("{:?}", audio.audio_format).as_str(), audio.bits_per_sample, audio.channels), (format, bits, channels), "{file}");
        assert!((0.1..1.0).contains(&audio.duration) && audio.bitrate > 0, "{file} : {} s, {} kb/s", audio.duration, audio.bitrate);
        if tagged {
            assert_eq!((audio.tags.title.as_deref(), audio.tags.artist.as_deref(), audio.tags.track_number), (Some("Essai"), Some("RustMusic"), Some(3)), "{file}");
        }
    }
}

/// Vrais fichiers d'un dossier (`RUSTMUSIC_TEST_FILES`) : analysés, décodés sur 5 s, jamais modifiés.
#[test]
#[ignore = "demande RUSTMUSIC_TEST_FILES"]
fn real_files_are_analysed_and_decoded() {
    use karbon_audio::decoder::{open_audio_decoder, DecoderOptions};
    let root = std::env::var("RUSTMUSIC_TEST_FILES").expect("RUSTMUSIC_TEST_FILES");
    let mut paths: Vec<_> = std::fs::read_dir(&root).unwrap().flatten().map(|e| e.path()).collect();
    paths.retain(|p| p.is_file() && crate::helper::files::audio_formats::is_audio_path(p));
    paths.sort();
    let mut failed = Vec::new();
    for path in &paths {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        let audio = match AudioAnalyser::analyse_for_import(path) {
            Ok(audio) => audio,
            Err(e) => {
                failed.push(format!("{name} : {e}"));
                continue;
            }
        };
        let decoded = open_audio_decoder(path, DecoderOptions::default()).and_then(|mut decoder| {
            let wanted = u64::from(decoder.spec().sample_rate) * 5;
            let mut frames = 0u64;
            while frames < wanted {
                let Some(block) = decoder.next_block()? else { break };
                frames += block.frames as u64;
            }
            Ok(frames)
        });
        println!("{:?} {} bits {} Hz {} c. {:.0} s {} kb/s | {:?} - {:?} | {decoded:?} | {name}", audio.audio_format, audio.bits_per_sample, audio.sample_rate, audio.channels, audio.duration, audio.bitrate, audio.tags.artist, audio.tags.title);
        if !decoded.as_ref().is_ok_and(|frames| *frames > 0) {
            failed.push(format!("{name} : {decoded:?}"));
        }
    }
    println!("{} fichiers, {} en échec", paths.len(), failed.len());
    assert!(!paths.is_empty() && failed.is_empty(), "{failed:#?}");
}
