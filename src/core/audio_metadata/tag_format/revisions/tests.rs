use crate::core::audio_analyser::audio_analyser::AudioAnalyser;
use crate::core::audio_metadata::test_mp3::{apev2, audio_frames, id3v1, id3v2};
use crate::entity::audio::audio_tags::AudioTags;

fn read(name: &str, blocks: &[Vec<u8>]) -> AudioTags {
    let dir = std::env::temp_dir().join(format!("rustmusic-tags-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("morceau.mp3");
    std::fs::write(&path, blocks.concat()).unwrap();
    let tags = AudioAnalyser::analyse_audio_file(&path).unwrap().tags;
    let _ = std::fs::remove_dir_all(&dir);
    tags
}

#[test]
fn id3v2_wins_over_a_trailing_id3v1() {
    let tags = read("viet", &[id3v2(&[("TIT2", "Bonjour Việt Nam")]), audio_frames(), id3v1("Bonjour Vi?t Nam", "", "", "", 0, 255)]);
    assert_eq!(tags.title.as_deref(), Some("Bonjour Việt Nam"));
}

#[test]
fn missing_and_empty_fields_come_from_the_id3v1() {
    let head = id3v2(&[("TIT2", "Un titre de plus de trente caractères"), ("TALB", ""), ("TRCK", "17")]);
    let tags = read("gaps", &[head, audio_frames(), id3v1("Un titre de plus de trente car", "Artiste", "Album   ", "1999", 5, 24)]);
    assert_eq!(tags.title.as_deref(), Some("Un titre de plus de trente caractères"));
    assert_eq!(tags.artist.as_deref(), Some("Artiste"));
    assert_eq!(tags.album.as_deref(), Some("Album"));
    assert_eq!(tags.year.as_deref(), Some("1999"));
    assert_eq!(tags.genre.as_deref(), Some("Soundtrack"));
    assert_eq!(tags.track_number, Some(17));
}

#[test]
fn an_mp3gain_block_does_not_hide_the_tags() {
    let gain = apev2(&[("MP3GAIN_MINMAX", "100,200"), ("REPLAYGAIN_TRACK_GAIN", "-3.200000 dB")]);
    let head = id3v2(&[("TIT2", "Titre"), ("TPE1", "Artiste"), ("TDRC", "2001")]);
    let tags = read("gain", &[head.clone(), audio_frames(), gain.clone()]);
    assert_eq!((tags.title.as_deref(), tags.artist.as_deref(), tags.year.as_deref()), (Some("Titre"), Some("Artiste"), Some("2001")));
    let tags = read("gain-v1", &[head, audio_frames(), gain, id3v1("Titre v1", "", "Album v1", "1999", 5, 255)]);
    assert_eq!((tags.title.as_deref(), tags.album.as_deref(), tags.year.as_deref()), (Some("Titre"), Some("Album v1"), Some("2001")));
}

#[test]
fn an_ape_block_comes_after_the_id3v2_and_before_the_id3v1() {
    let ape = apev2(&[("Title", "Titre APE"), ("Artist", "Artiste APE"), ("Album", "Album APE")]);
    let tags = read("ape", &[id3v2(&[("TIT2", "Titre")]), audio_frames(), ape, id3v1("Titre v1", "Artiste v1", "Album v1", "1999", 0, 255)]);
    assert_eq!(tags.title.as_deref(), Some("Titre"));
    assert_eq!(tags.artist.as_deref(), Some("Artiste APE"));
    assert_eq!(tags.album.as_deref(), Some("Album APE"));
    assert_eq!(tags.year.as_deref(), Some("1999"));
}

#[test]
fn an_empty_id3v1_adds_nothing() {
    let mut empty = vec![0u8; 128];
    empty[..3].copy_from_slice(b"TAG");
    let tags = read("empty", &[id3v2(&[("TIT2", "Titre")]), audio_frames(), empty.clone()]);
    assert_eq!((tags.title.as_deref(), tags.genre, tags.track_number), (Some("Titre"), None, None));
    let tags = read("empty-only", &[audio_frames(), empty]);
    assert_eq!((tags.title, tags.genre, tags.track_number), (None, None, None));
}

#[test]
fn an_ape_header_is_not_read_as_an_id3v1() {
    let ape = apev2(&[("MP3GAIN_MINMAX", "100,200"), ("REPLAYGAIN_TRACK_GAIN", "-3.2 dB")]);
    assert_eq!(ape.len(), 131, "« TAG » tombe à 128 octets de la fin");
    let tags = read("trap", &[id3v2(&[("TIT2", "Titre")]), audio_frames(), ape]);
    assert_eq!((tags.title.as_deref(), tags.comment, tags.genre), (Some("Titre"), None, None));
}
