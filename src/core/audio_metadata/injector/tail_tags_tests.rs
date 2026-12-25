use std::path::PathBuf;

use super::apply;
use crate::core::audio_analyser::audio_analyser::AudioAnalyser;
use crate::core::audio_metadata::injector::edit::{FieldEdit, TagEdit};
use crate::core::audio_metadata::test_mp3::{apev2, audio_frames, id3v1, id3v2};
use crate::entity::audio::audio_tags::AudioTags;

struct Mp3(PathBuf);

impl Mp3 {
    fn new(name: &str, blocks: &[Vec<u8>]) -> Self {
        let dir = std::env::temp_dir().join(format!("rustmusic-tail-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("morceau.mp3");
        std::fs::write(&path, blocks.concat()).unwrap();
        Self(path)
    }

    fn edit(&self, edit: TagEdit) -> AudioTags {
        apply(&self.0, &edit).unwrap();
        let frames = audio_frames();
        assert!(self.bytes().windows(frames.len()).any(|bytes| bytes == frames), "l'audio a changé");
        AudioAnalyser::analyse_audio_file(&self.0).unwrap().tags
    }

    fn bytes(&self) -> Vec<u8> {
        std::fs::read(&self.0).unwrap()
    }
}

impl Drop for Mp3 {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(self.0.parent().unwrap());
    }
}

fn title(text: &str) -> TagEdit {
    TagEdit { title: FieldEdit::Set(text.into()), ..Default::default() }
}

#[test]
fn fields_held_only_by_the_id3v1_survive_an_edit() {
    let mut tail = id3v1("Vieux titre", "Artiste", "Album", "1999", 5, 24);
    tail[97..108].copy_from_slice(b"Commentaire");
    let file = Mp3::new("survive", &[id3v2(&[("TIT2", "Titre")]), audio_frames(), tail]);
    for text in ["Nouveau", "Encore un autre, réécrit sur place"] {
        let tags = file.edit(title(text));
        assert_eq!(tags.title.as_deref(), Some(text));
        assert_eq!((tags.artist.as_deref(), tags.album.as_deref()), (Some("Artiste"), Some("Album")));
        assert_eq!((tags.year.as_deref(), tags.genre.as_deref()), (Some("1999"), Some("Soundtrack")));
        assert_eq!((tags.track_number, tags.comment.as_deref()), (Some(5), Some("Commentaire")));
    }
    let bytes = file.bytes();
    let block = &bytes[bytes.len() - 128..];
    assert_eq!((&block[..3], &block[33..40], &block[97..108], block[126]), (&b"TAG"[..], &b"Artiste"[..], &b"Commentaire"[..], 5));
}

#[test]
fn a_cleared_field_does_not_come_back() {
    let ape = apev2(&[("Album", "Album APE"), ("Track", "5/9"), ("REPLAYGAIN_TRACK_GAIN", "-3.2 dB")]);
    let file = Mp3::new("clear", &[id3v2(&[("TIT2", "Titre"), ("TALB", "Album")]), audio_frames(), ape, id3v1("Titre", "Artiste", "Album v1", "1999", 5, 24)]);
    let tags = file.edit(TagEdit {
        album: FieldEdit::Clear,
        genre: FieldEdit::Clear,
        year: FieldEdit::Clear,
        track_number: FieldEdit::Clear,
        total_tracks: FieldEdit::Clear,
        ..Default::default()
    });
    assert_eq!((tags.album, tags.genre, tags.year), (None, None, None));
    assert_eq!((tags.track_number, tags.total_tracks), (None, None));
    assert_eq!((tags.title.as_deref(), tags.artist.as_deref()), (Some("Titre"), Some("Artiste")));
    let bytes = file.bytes();
    assert!(bytes.windows(21).any(|w| w == b"REPLAYGAIN_TRACK_GAIN"), "le gain d'mp3gain reste");
    assert!(!bytes.windows(9).any(|w| w == b"Album APE"));
}

#[test]
fn one_half_of_the_track_pair_keeps_the_other() {
    let ape = apev2(&[("Track", "5/9")]);
    let file = Mp3::new("pair", &[id3v2(&[("TIT2", "Titre")]), audio_frames(), ape]);
    let tags = file.edit(TagEdit { track_number: FieldEdit::Set(6), ..Default::default() });
    assert_eq!((tags.track_number, tags.total_tracks), (Some(6), Some(9)));
}

#[test]
fn an_empty_id3v1_does_not_become_blues() {
    let mut empty = vec![0u8; 128];
    empty[..3].copy_from_slice(b"TAG");
    let file = Mp3::new("blues", &[id3v2(&[("TIT2", "Titre")]), audio_frames(), empty]);
    assert_eq!(file.edit(title("Nouveau")).genre, None);
}

#[test]
fn an_ape_header_is_not_rewritten_as_an_id3v1() {
    let ape = apev2(&[("MP3GAIN_MINMAX", "100,200"), ("REPLAYGAIN_TRACK_GAIN", "-3.2 dB")]);
    let file = Mp3::new("trap", &[id3v2(&[("TIT2", "Titre")]), audio_frames(), ape]);
    file.edit(title("Nouveau"));
    let bytes = file.bytes();
    // Le pied APE reste la fin du fichier : aucun ID3v1 n'a été écrit à sa place.
    assert_eq!(&bytes[bytes.len() - 32..bytes.len() - 24], b"APETAGEX");
    assert!(bytes.windows(14).any(|w| w == b"MP3GAIN_MINMAX"), "le bloc d'mp3gain a perdu ses champs");
}

/// Un bloc APE qui ne porte pas le champ modifié reste tel quel, comme en 0.5.
#[test]
fn an_unrelated_ape_block_is_left_byte_for_byte() {
    let ape = apev2(&[("MP3GAIN_MINMAX", "100,200"), ("REPLAYGAIN_TRACK_GAIN", "-3.2 dB")]);
    let file = Mp3::new("unrelated", &[id3v2(&[("TIT2", "Titre")]), audio_frames(), ape.clone()]);
    file.edit(title("Nouveau"));
    assert!(file.bytes().ends_with(&ape), "le bloc APE a été réécrit");
}

/// Un bloc APE abîmé est laissé tel quel.
#[test]
fn a_damaged_ape_block_is_left_alone() {
    let mut ape = apev2(&[("Title", "Titre APE")]);
    let count = ape.len() - 16;
    ape[count] = 9;
    let file = Mp3::new("damaged", &[id3v2(&[("TIT2", "Titre")]), audio_frames(), ape.clone()]);
    file.edit(title("Nouveau"));
    assert!(file.bytes().ends_with(&ape));
}
