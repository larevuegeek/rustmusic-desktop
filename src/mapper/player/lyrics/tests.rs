use super::{lyrics_origin_of, lyrics_source_shown, LyricsOrigin};

#[test]
fn the_badge_names_the_file_actually_read() {
    assert_eq!(lyrics_origin_of("sidecar", true), Some(LyricsOrigin::File("lyricsfile.yaml")));
    assert_eq!(lyrics_origin_of("sidecar", false), Some(LyricsOrigin::File("lrc")));
    assert_eq!(lyrics_origin_of("embedded", true), Some(LyricsOrigin::File("lyricsfile.yaml")));
    assert_eq!(lyrics_origin_of("embedded", false), Some(LyricsOrigin::Source("mini.src_embedded")));
    assert_eq!(lyrics_origin_of("lrclib", false), Some(LyricsOrigin::Source("mini.src_lrclib")));
    assert_eq!(lyrics_origin_of("none", false), None);
}

#[test]
fn lrclib_is_named_for_its_words_on_file_lines() {
    assert_eq!(lyrics_source_shown("sidecar", true, true), "lrclib");
    // Mode Lignes : le fichier, qui donne les lignes.
    assert_eq!(lyrics_source_shown("sidecar", true, false), "sidecar");
    assert_eq!(lyrics_source_shown("embedded", false, true), "embedded");
}
