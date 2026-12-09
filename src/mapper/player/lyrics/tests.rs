use super::{lyrics_origin_of, LyricsOrigin};

#[test]
fn the_badge_names_the_file_actually_read() {
    assert_eq!(lyrics_origin_of("sidecar", true), Some(LyricsOrigin::File("lyricsfile.yaml")));
    assert_eq!(lyrics_origin_of("sidecar", false), Some(LyricsOrigin::File("lrc")));
    assert_eq!(lyrics_origin_of("embedded", true), Some(LyricsOrigin::File("lyricsfile.yaml")));
    assert_eq!(lyrics_origin_of("embedded", false), Some(LyricsOrigin::Source("mini.src_embedded")));
    assert_eq!(lyrics_origin_of("lrclib", false), Some(LyricsOrigin::Source("mini.src_lrclib")));
    assert_eq!(lyrics_origin_of("none", false), None);
}
