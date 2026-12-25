//! Écriture des tags par karbon-audio, vue de l'injecteur : ceux de la 0.5 et ceux de la 0.6.

use std::fs;
use std::path::{Path, PathBuf};

use karbon_audio::tags::{read_tags, write_tags, TagKey, WriteOptions};

use super::{apply, detect_writable, InjectError, WritableFormat};
use crate::core::audio_analyser::audio_analyser::AudioAnalyser;
use crate::core::audio_metadata::injector::edit::{FieldEdit, ImagePlan, ImageSlot, ImageSource, TagEdit};
use crate::core::audio_metadata::injector::image_prep::image_id;
use crate::core::audio_metadata::test_mp3::{audio_frames, id3v2};
use crate::entity::audio::audio_tags::{AudioTags, ImageType};

/// Copie de travail, effacée à la fin.
struct Work(PathBuf);

impl Work {
    fn bytes(name: &str, test: &str, content: &[u8]) -> Self {
        let dir = std::env::temp_dir().join(format!("rustmusic-inject-{test}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join(name);
        fs::write(&path, content).unwrap();
        Self(path)
    }

    fn fixture(name: &str, test: &str) -> Self {
        let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(name);
        Self::bytes(name, test, &fs::read(source).unwrap())
    }

    fn tags(&self) -> AudioTags {
        AudioAnalyser::analyse_audio_file(&self.0).unwrap().tags
    }

    fn data(&self) -> Vec<u8> {
        fs::read(&self.0).unwrap()
    }
}

impl Drop for Work {
    fn drop(&mut self) {
        if let Some(dir) = self.0.parent() {
            let _ = fs::remove_dir_all(dir);
        }
    }
}

fn dsf_file() -> Vec<u8> {
    let data_len = 2 * 2 * 4096;
    let mut file = b"DSD ".to_vec();
    file.extend_from_slice(&28u64.to_le_bytes());
    file.extend_from_slice(&((28 + 52 + 12 + data_len) as u64).to_le_bytes());
    file.extend_from_slice(&0u64.to_le_bytes());
    file.extend_from_slice(b"fmt ");
    file.extend_from_slice(&52u64.to_le_bytes());
    for value in [1u32, 0, 2, 2, 2_822_400, 1] {
        file.extend_from_slice(&value.to_le_bytes());
    }
    file.extend_from_slice(&(2 * 4096 * 8u64).to_le_bytes());
    file.extend_from_slice(&4096u32.to_le_bytes());
    file.extend_from_slice(&0u32.to_le_bytes());
    file.extend_from_slice(b"data");
    file.extend_from_slice(&((12 + data_len) as u64).to_le_bytes());
    file.extend((0..data_len).map(|index| (index % 251) as u8));
    file
}

fn dff_samples() -> Vec<u8> {
    (0..20_000u32).map(|index| (index % 253) as u8).collect()
}

fn dff_file() -> Vec<u8> {
    let chunk = |id: &[u8; 4], content: &[u8]| {
        let mut out = id.to_vec();
        out.extend_from_slice(&(content.len() as u64).to_be_bytes());
        out.extend_from_slice(content);
        if content.len() % 2 == 1 {
            out.push(0);
        }
        out
    };
    let mut prop = b"SND ".to_vec();
    prop.extend(chunk(b"FS  ", &2_822_400u32.to_be_bytes()));
    prop.extend(chunk(b"CHNL", &[&2u16.to_be_bytes()[..], b"SLFTSRGT"].concat()));
    prop.extend(chunk(b"CMPR", b"DSD \x0enot compressed\0"));
    let mut body = b"DSD ".to_vec();
    body.extend(chunk(b"FVER", &0x0105_0000u32.to_be_bytes()));
    body.extend(chunk(b"PROP", &prop));
    body.extend(chunk(b"DSD ", &dff_samples()));
    let mut file = b"FRM8".to_vec();
    file.extend_from_slice(&(body.len() as u64).to_be_bytes());
    file.extend(body);
    file
}

fn mp3_file() -> Vec<u8> {
    [id3v2(&[("TIT2", "Ancien")]), audio_frames()].concat()
}

/// Les octets du son d'un fichier, à retrouver intacts après l'écriture.
fn audio_payload(name: &str, data: &[u8]) -> Vec<u8> {
    match name.rsplit('.').next().unwrap() {
        "mp3" => audio_frames(),
        "dff" => dff_samples(),
        "dsf" => data[28 + 52 + 12..].to_vec(),
        "flac" => {
            // Trames après le dernier bloc de métadonnées.
            let mut pos = 4;
            loop {
                let last = data[pos] & 0x80 != 0;
                pos += 4 + u32::from_be_bytes([0, data[pos + 1], data[pos + 2], data[pos + 3]]) as usize;
                if last {
                    break data[pos..].to_vec();
                }
            }
        }
        _ => {
            // MP4 : contenu de l'atome `mdat`.
            let at = data.windows(4).position(|w| w == b"mdat").unwrap();
            let size = u32::from_be_bytes(data[at - 4..at].try_into().unwrap()) as usize;
            data[at + 4..at - 4 + size].to_vec()
        }
    }
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack.windows(needle.len()).any(|w| w == needle)
}

fn every_field() -> TagEdit {
    TagEdit {
        title: FieldEdit::Set("Blue in Green".into()),
        artist: FieldEdit::Set("Miles Davis".into()),
        album: FieldEdit::Set("Kind of Blue".into()),
        album_artist: FieldEdit::Set("Miles Davis Sextet".into()),
        year: FieldEdit::Set("1959".into()),
        genre: FieldEdit::Set("Jazz modal".into()),
        comment: FieldEdit::Set("Prise unique, été 1959".into()),
        composer: FieldEdit::Set("Bill Evans".into()),
        track_number: FieldEdit::Set(3),
        total_tracks: FieldEdit::Set(5),
        disc_number: FieldEdit::Set(1),
        total_discs: FieldEdit::Set(2),
        images: ImagePlan::Keep,
    }
}

fn working_copies(test: &str) -> Vec<Work> {
    let mut list: Vec<Work> = ["flac16.flac", "flac24.flac", "alac16.m4a", "alac24.m4a"].iter().map(|f| Work::fixture(f, &format!("{test}-{f}"))).collect();
    list.push(Work::bytes("piste.mp3", &format!("{test}-mp3"), &mp3_file()));
    list.push(Work::bytes("piste.dsf", &format!("{test}-dsf"), &dsf_file()));
    list.push(Work::bytes("piste.dff", &format!("{test}-dff"), &dff_file()));
    list
}

#[test]
fn writes_every_field_on_the_five_formats_and_leaves_the_audio() {
    for file in working_copies("all") {
        let name = file.0.file_name().unwrap().to_string_lossy().to_string();
        let audio = audio_payload(&name, &file.data());
        apply(&file.0, &every_field()).unwrap_or_else(|e| panic!("{name}: {e}"));
        let t = file.tags();
        assert_eq!((t.title.as_deref(), t.artist.as_deref(), t.album.as_deref()), (Some("Blue in Green"), Some("Miles Davis"), Some("Kind of Blue")), "{name}");
        assert_eq!((t.album_artist.as_deref(), t.year.as_deref(), t.genre.as_deref()), (Some("Miles Davis Sextet"), Some("1959"), Some("Jazz modal")), "{name}");
        assert_eq!((t.comment.as_deref(), t.composer.as_deref()), (Some("Prise unique, été 1959"), Some("Bill Evans")), "{name}");
        assert_eq!((t.track_number, t.total_tracks, t.disc_number, t.total_discs), (Some(3), Some(5), Some(1), Some(2)), "{name}");
        assert!(contains(&file.data(), &audio), "{name} : le son a changé");
        // Une seconde écriture ne fait pas grossir le fichier (tags non empilés).
        let size = file.data().len();
        apply(&file.0, &TagEdit { title: FieldEdit::Set("Blue in Green.".into()), ..Default::default() }).unwrap();
        assert!(file.data().len() <= size + 1, "{name} : tags empilés");
        assert_eq!(file.tags().album.as_deref(), Some("Kind of Blue"), "{name}");
    }
}

#[test]
fn dsf_header_and_dff_form_size_follow_the_new_tag() {
    let dsf = Work::bytes("piste.dsf", "dsf-header", &dsf_file());
    apply(&dsf.0, &every_field()).unwrap();
    let data = dsf.data();
    let total = u64::from_le_bytes(data[12..20].try_into().unwrap());
    let pointer = u64::from_le_bytes(data[20..28].try_into().unwrap());
    assert_eq!(total, data.len() as u64);
    assert_eq!(&data[pointer as usize..pointer as usize + 3], b"ID3");

    let dff = Work::bytes("piste.dff", "dff-size", &dff_file());
    apply(&dff.0, &every_field()).unwrap();
    let data = dff.data();
    assert_eq!(u64::from_be_bytes(data[4..12].try_into().unwrap()) + 12, data.len() as u64);
}

#[test]
fn clearing_removes_the_field_and_unknown_fields_survive() {
    for file in working_copies("clear") {
        let name = file.0.file_name().unwrap().to_string_lossy().to_string();
        let mut planted = read_tags(&file.0).unwrap();
        planted.set(TagKey::Genre, "Rock");
        planted.set(TagKey::MusicBrainzAlbumId, "abc-123");
        planted.set(TagKey::ReplayGainTrackGain, "-3.20 dB");
        write_tags(&file.0, &planted, &WriteOptions::default()).unwrap();

        apply(&file.0, &TagEdit { genre: FieldEdit::Clear, title: FieldEdit::Set("Titre".into()), ..Default::default() }).unwrap();
        let tags = read_tags(&file.0).unwrap();
        assert_eq!(tags.get(&TagKey::Genre), None, "{name}");
        assert_eq!(tags.get(&TagKey::MusicBrainzAlbumId), Some("abc-123"), "{name}");
        assert_eq!(tags.get(&TagKey::ReplayGainTrackGain), Some("-3.20 dB"), "{name}");
    }
}

/// Commentaires Vorbis bruts d'un FLAC.
fn vorbis_fields(data: &[u8]) -> Vec<String> {
    let mut pos = 4;
    loop {
        let last = data[pos] & 0x80 != 0;
        let len = u32::from_be_bytes([0, data[pos + 1], data[pos + 2], data[pos + 3]]) as usize;
        if data[pos] & 0x7F == 4 {
            let block = &data[pos + 4..pos + 4 + len];
            let le = |at: usize| u32::from_le_bytes(block[at..at + 4].try_into().unwrap()) as usize;
            let mut at = 4 + le(0);
            let count = le(at);
            at += 4;
            let mut out = Vec::new();
            for _ in 0..count {
                let size = le(at);
                out.push(String::from_utf8_lossy(&block[at + 4..at + 4 + size]).into_owned());
                at += 4 + size;
            }
            return out;
        }
        pos += 4 + len;
        if last {
            return Vec::new();
        }
    }
}

#[test]
fn flac_synonyms_are_purged_and_a_pair_untangled() {
    let file = Work::fixture("flac16.flac", "synonyms");
    let mut planted = read_tags(&file.0).unwrap();
    planted.set(TagKey::Native("TOTALTRACKS".into()), "99");
    planted.set(TagKey::Native("ALBUM ARTIST".into()), "Ancien");
    planted.set(TagKey::TrackNumber, "3/12");
    write_tags(&file.0, &planted, &WriteOptions::default()).unwrap();

    apply(&file.0, &TagEdit { total_tracks: FieldEdit::Set(14), album_artist: FieldEdit::Set("Nouveau".into()), ..Default::default() }).unwrap();
    let fields = vorbis_fields(&file.data());
    let has = |f: &str| fields.iter().any(|x| x.eq_ignore_ascii_case(f));
    assert!(has("TRACKNUMBER=3") && has("TRACKTOTAL=14") && has("ALBUMARTIST=Nouveau"), "{fields:?}");
    assert!(!fields.iter().any(|f| f.to_ascii_uppercase().starts_with("TOTALTRACKS") || f.to_ascii_uppercase().starts_with("ALBUM ARTIST")), "{fields:?}");
}

#[test]
fn one_half_of_a_pair_keeps_the_other() {
    let file = Work::fixture("flac16.flac", "half");
    apply(&file.0, &TagEdit { track_number: FieldEdit::Set(5), total_tracks: FieldEdit::Set(9), ..Default::default() }).unwrap();
    apply(&file.0, &TagEdit { track_number: FieldEdit::Set(6), ..Default::default() }).unwrap();
    let t = file.tags();
    assert_eq!((t.track_number, t.total_tracks), (Some(6), Some(9)));
    apply(&file.0, &TagEdit { total_tracks: FieldEdit::Clear, ..Default::default() }).unwrap();
    let t = file.tags();
    assert_eq!((t.track_number, t.total_tracks), (Some(6), None));
}

#[test]
fn the_id3v2_version_of_the_file_is_kept() {
    // ID3v2.3 (tailles ordinaires), lu par tous les logiciels : il le reste.
    let mut v23 = b"ID3\x03\0\0\0\0\0\x0fTIT2\0\0\0\x05\0\0\0Titr".to_vec();
    v23.extend(audio_frames());
    let file = Work::bytes("piste.mp3", "v23", &v23);
    apply(&file.0, &TagEdit { title: FieldEdit::Set("Été".into()), ..Default::default() }).unwrap();
    assert_eq!(&file.data()[..4], b"ID3\x03");
    assert_eq!(file.tags().title.as_deref(), Some("Été"));

    let file = Work::bytes("piste.mp3", "v24", &mp3_file());
    apply(&file.0, &TagEdit { title: FieldEdit::Set("Été".into()), ..Default::default() }).unwrap();
    assert_eq!(&file.data()[..4], b"ID3\x04");
}

#[test]
fn an_empty_edit_leaves_the_file_byte_for_byte_identical() {
    let file = Work::bytes("piste.mp3", "empty", &mp3_file());
    apply(&file.0, &TagEdit::default()).unwrap();
    assert_eq!(file.data(), mp3_file());
}

#[cfg(windows)]
#[test]
fn a_read_only_file_is_written_and_stays_read_only() {
    let file = Work::fixture("flac16.flac", "readonly");
    let mut permissions = fs::metadata(&file.0).unwrap().permissions();
    permissions.set_readonly(true);
    fs::set_permissions(&file.0, permissions).unwrap();
    apply(&file.0, &TagEdit { title: FieldEdit::Set("Protégé".into()), ..Default::default() }).unwrap();
    assert_eq!(file.tags().title.as_deref(), Some("Protégé"));
    let mut permissions = fs::metadata(&file.0).unwrap().permissions();
    assert!(permissions.readonly(), "l'attribut lecture seule a été perdu");
    #[allow(clippy::permissions_set_readonly_false)]
    permissions.set_readonly(false);
    fs::set_permissions(&file.0, permissions).unwrap();
}

#[test]
fn permission_denied_says_what_to_do() {
    let error = InjectError::from(std::io::Error::from(std::io::ErrorKind::PermissionDenied));
    assert!(matches!(&error, InjectError::Io(m) if m.contains("partage réseau")), "{error}");
}

#[test]
fn impostors_and_cue_tracks_are_refused_untouched() {
    for (name, content) in [("faux.mp3", b"pas un mp3 du tout".to_vec()), ("faux.m4a", b"\0\0\0\x20moov".to_vec()), ("brut.aac", vec![0xFF, 0xF1, 0x50, 0x80])] {
        let file = Work::bytes(name, &format!("impostor-{name}"), &content);
        assert_eq!(detect_writable(&file.0), WritableFormat::Unsupported, "{name}");
        assert!(matches!(apply(&file.0, &TagEdit { title: FieldEdit::Set("x".into()), ..Default::default() }), Err(InjectError::UnsupportedFormat(_))));
        assert_eq!(file.data(), content, "{name}");
    }
    for (file, format) in [(Work::fixture("alac16.m4a", "router-m4a"), WritableFormat::Mp4), (Work::bytes("p.dsf", "router-dsf", &dsf_file()), WritableFormat::Dsf)] {
        assert_eq!(detect_writable(&file.0), format);
    }
    assert_eq!(detect_writable(Path::new("/m/album.flac#cue/3")), WritableFormat::Unsupported);
}

// ─── Images ───

fn new_image(data: &[u8], kind: u8) -> ImageSlot {
    ImageSlot { source: ImageSource::New { data: data.to_vec(), mime_type: "image/jpeg".into(), width: 1, height: 1 }, picture_type: kind, description: String::new() }
}

fn existing(data: &[u8], kind: u8) -> ImageSlot {
    ImageSlot { source: ImageSource::Existing(image_id(data)), picture_type: kind, description: String::new() }
}

fn images(file: &Work) -> Vec<(Vec<u8>, Option<ImageType>)> {
    file.tags().attached_images.into_iter().map(|i| (i.image_data, i.image_type)).collect()
}

fn with_images(slots: Vec<ImageSlot>) -> TagEdit {
    TagEdit { images: ImagePlan::Replace(slots), ..Default::default() }
}

fn image_copies(test: &str) -> Vec<Work> {
    vec![
        Work::bytes("piste.mp3", &format!("{test}-mp3"), &mp3_file()),
        Work::fixture("flac16.flac", &format!("{test}-flac")),
        Work::fixture("alac16.m4a", &format!("{test}-m4a")),
        Work::bytes("piste.dsf", &format!("{test}-dsf"), &dsf_file()),
    ]
}

#[test]
fn images_are_added_reordered_promoted_and_removed() {
    for file in image_copies("images") {
        let name = file.0.file_name().unwrap().to_string_lossy().to_string();
        apply(&file.0, &with_images(vec![new_image(b"\xFF\xD8pochette\xFF\xD9", 3), new_image(b"\xFF\xD8verso\xFF\xD9", 4), new_image(b"\xFF\xD8livret\xFF\xD9", 5)])).unwrap();
        let first = images(&file);
        assert_eq!(first.len(), 3, "{name}");
        assert!(matches!(first[0].1, Some(ImageType::CoverFront)), "{name}");

        // Le livret promu pochette, en tête, octets inchangés ; l'ancienne pochette retirée.
        apply(&file.0, &with_images(vec![existing(b"\xFF\xD8livret\xFF\xD9", 3), existing(b"\xFF\xD8verso\xFF\xD9", 4)])).unwrap();
        let after = images(&file);
        assert_eq!(after.iter().map(|(d, _)| d.as_slice()).collect::<Vec<_>>(), [&b"\xFF\xD8livret\xFF\xD9"[..], &b"\xFF\xD8verso\xFF\xD9"[..]], "{name}");
        assert!(matches!(after[0].1, Some(ImageType::CoverFront)), "{name}");

        // Le texte seul ne touche pas aux images.
        apply(&file.0, &TagEdit { title: FieldEdit::Set("Titre".into()), ..Default::default() }).unwrap();
        assert_eq!(images(&file).len(), 2, "{name}");

        apply(&file.0, &with_images(Vec::new())).unwrap();
        assert!(images(&file).is_empty(), "{name}");
    }
}

#[test]
fn setting_the_cover_keeps_the_other_images() {
    // MP4 : l'atome `covr` n'a pas de type, toutes ses images comptent pour des pochettes.
    for file in image_copies("setcover").into_iter().filter(|f| !f.0.to_string_lossy().ends_with(".m4a")) {
        let name = file.0.file_name().unwrap().to_string_lossy().to_string();
        apply(&file.0, &with_images(vec![new_image(b"\xFF\xD8ancienne\xFF\xD9", 3), new_image(b"\xFF\xD8verso\xFF\xD9", 4)])).unwrap();
        apply(&file.0, &TagEdit { images: ImagePlan::SetCover(new_image(b"\xFF\xD8nouvelle\xFF\xD9", 0)), ..Default::default() }).unwrap();
        let after = images(&file);
        assert_eq!(after.iter().map(|(d, _)| d.as_slice()).collect::<Vec<_>>(), [&b"\xFF\xD8nouvelle\xFF\xD9"[..], &b"\xFF\xD8verso\xFF\xD9"[..]], "{name}");
        assert!(matches!(after[0].1, Some(ImageType::CoverFront)), "{name}");
    }
}

#[test]
fn only_the_first_front_cover_keeps_its_type() {
    let file = Work::fixture("flac16.flac", "twocovers");
    apply(&file.0, &with_images(vec![new_image(b"\xFF\xD8a\xFF\xD9", 3), new_image(b"\xFF\xD8b\xFF\xD9", 3)])).unwrap();
    let all = images(&file);
    assert_eq!(all.len(), 2);
    assert_eq!(all.iter().filter(|(_, t)| matches!(t, Some(ImageType::CoverFront))).count(), 1);
}

#[test]
fn an_unknown_image_reference_is_refused_before_writing() {
    let file = Work::fixture("flac16.flac", "unknown-image");
    let before = file.data();
    let edit = TagEdit { title: FieldEdit::Set("x".into()), images: ImagePlan::Replace(vec![existing(b"absente", 3)]), ..Default::default() };
    assert!(matches!(apply(&file.0, &edit), Err(InjectError::InvalidRequest(_))));
    assert_eq!(file.data(), before, "le fichier a été touché");
}

/// Formats ajoutés en 0.6 : tags et pochette écrits, relus, et le son inchangé.
#[test]
fn formats_added_in_0_6_are_written_without_touching_the_sound() {
    for name in ["ape16.ape", "wavpack32.wv", "tta16.tta", "musepack.mpc", "wma.wma", "dts51.dts", "ac3_51.ac3", "eac3.eac3"] {
        let file = Work::fixture(name, &format!("v06-{}", name.replace('.', "-")));
        assert_eq!(detect_writable(&file.0), WritableFormat::Other, "{name}");
        let before = samples(&file.0);
        assert!(!before.is_empty(), "{name}");
        let images = ImagePlan::Replace(vec![new_image(b"\xFF\xD8\xFFpochette", 3)]);
        let set = |text: &str| FieldEdit::Set(text.to_string());
        apply(&file.0, &TagEdit { title: set("Été"), artist: set("Zoé"), album: set("Album"), track_number: FieldEdit::Set(7), images, ..Default::default() }).unwrap();
        let tags = file.tags();
        assert_eq!((tags.title.as_deref(), tags.artist.as_deref(), tags.album.as_deref(), tags.track_number), (Some("Été"), Some("Zoé"), Some("Album"), Some(7)), "{name}");
        assert_eq!(tags.attached_images.len(), 1, "{name}");
        assert_eq!(tags.attached_images[0].image_data, b"\xFF\xD8\xFFpochette", "{name}");
        assert_eq!(detect_writable(&file.0), WritableFormat::Other, "{name} : encore modifiable après l'écriture");
        assert!(samples(&file.0) == before, "{name} : son altéré");
    }
    let impostor = Work::bytes("faux.ape", "v06-impostor", b"pas un APE du tout, juste du texte");
    assert_eq!(detect_writable(&impostor.0), WritableFormat::Unsupported);
}

/// Tous les échantillons décodés, en octets.
fn samples(path: &Path) -> Vec<u8> {
    use karbon_audio::decoder::{open_audio_decoder, AudioPlanes, DecoderOptions};
    let mut decoder = open_audio_decoder(path, DecoderOptions::default()).unwrap();
    let mut out = Vec::new();
    while let Some(block) = decoder.next_block().unwrap() {
        for channel in 0..usize::from(block.spec.channels) {
            match block.planes {
                AudioPlanes::Int(planes) => out.extend(planes[channel][..block.frames].iter().flat_map(|s| s.to_le_bytes())),
                AudioPlanes::Float(planes) => out.extend(planes[channel][..block.frames].iter().flat_map(|s| s.to_le_bytes())),
                AudioPlanes::Dsd(_) => unreachable!(),
            }
        }
    }
    out
}
