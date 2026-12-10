use super::*;
use crate::core::audio_lyrics::sidecar::SaveFormat;

const WORDS: &str = "version: '1.0'\nmetadata:\n  title: T\n  artist: A\nlines:\n  - text: 'Un deux'\n    start_ms: 0\n    words:\n      - text: 'Un '\n        start_ms: 0\n      - text: 'deux'\n        start_ms: 400\n";
const LINES: &str = "version: '1.0'\nmetadata:\n  title: T\n  artist: A\nlines:\n  - text: 'Un deux'\n    start_ms: 0\n";

fn lyrics(synced: Option<&str>, yaml: Option<&str>) -> Lyrics {
    Lyrics {
        track_id: "t".into(),
        plain: Some("Un deux".into()),
        synced: synced.map(Into::into),
        source: LyricsSource::Lrclib,
        fetched_at: 0,
        lrclib_id: None,
        lyricsfile: yaml.map(Into::into),
        online_words: None,
        online_words_checked_at: None,
        words_online: false,
        words_lookup: false,
    }
}

/// Paroles d'un `.lrc` posé à côté ; vide : Lyricsfile demandé, rien de mot à mot.
fn local(yaml: Option<&str>, online: Option<&str>, checked: Option<i64>) -> Lyrics {
    Lyrics {
        source: LyricsSource::Sidecar,
        online_words: online.map(Into::into),
        online_words_checked_at: checked,
        ..lyrics(Some("[00:00.00]Un deux"), Some(yaml.unwrap_or_default()))
    }
}

#[test]
fn file_lines_take_the_words_found_on_lrclib() {
    let l = with_words(local(None, Some(WORDS), Some(1)));
    assert!(l.words_online && !l.words_lookup);
    assert_eq!((l.shown_words(), l.synced.as_deref()), (Some(WORDS), Some("[00:00.00]Un deux")));
    // Le Lyricsfile posé à côté passe avant.
    let l = with_words(local(Some(WORDS), Some(WORDS), Some(1)));
    assert!(!l.words_online && !l.words_lookup);
    // Un Lyricsfile à côté sans mots laisse la place à ceux de LRCLIB.
    assert!(with_words(local(Some(LINES), Some(WORDS), Some(1))).words_online);
}

#[test]
fn lrclib_is_asked_once_for_words() {
    assert!(with_words(local(None, None, None)).words_lookup);
    assert!(!with_words(local(None, None, Some(1))).words_lookup);
    // Rien trouvé la première fois : pas redemandé.
    assert!(!with_words(local(None, Some(""), Some(1))).words_lookup);
    // Rien à demander : mots déjà là, ou paroles venues de LRCLIB.
    assert!(!with_words(local(Some(WORDS), None, None)).words_lookup);
    assert!(!with_words(lyrics(Some("[00:00.00]Un deux"), None)).words_lookup);
}

#[test]
fn words_of_another_version_are_left_out() {
    let mine = |synced: &str| Lyrics { synced: Some(synced.into()), ..local(None, None, None) };
    assert!(same_song(&mine("[ar:A]\n[00:00.00][00:10.00] Un, DEUX !"), WORDS));
    assert!(!same_song(&mine("[00:00.00]Tout autre chose\n[00:02.00]Encore"), WORDS));
    assert!(!same_song(&mine("[ar:A]"), WORDS));
    // Texte brut seulement : comparé ligne à ligne lui aussi.
    assert!(same_song(&Lyrics { synced: None, ..local(None, None, None) }, WORDS));
}

#[test]
fn only_the_words_are_written_beside_file_lyrics() {
    let audio = std::path::Path::new("Chanson.flac");
    let names = |files: Vec<(std::path::PathBuf, String)>| files.into_iter().map(|(p, _)| p.to_string_lossy().into_owned()).collect::<Vec<_>>();
    let l = local(None, Some(WORDS), Some(1));
    assert!(online_words_to_save(audio, &l, SaveFormat::Lrc).is_empty());
    assert_eq!(names(online_words_to_save(audio, &l, SaveFormat::Both)), ["Chanson.lyricsfile.yaml"]);
    assert_eq!(names(online_words_to_save(audio, &l, SaveFormat::Lyricsfile)), ["Chanson.lyricsfile.yaml"]);
    assert!(online_words_to_save(audio, &local(None, Some(LINES), Some(1)), SaveFormat::Lyricsfile).is_empty());
}
