//! Paroles trouvées avec le fichier, avant toute recherche en ligne.

use super::{embedded, sidecar};
use crate::entity::audio_lyrics::lyrics::LyricsSource;

/// Paroles locales : leur source, puis le texte brut ou le LRC synchronisé, et le
/// Lyricsfile posé à côté.
#[derive(Debug, PartialEq)]
pub struct LocalLyrics {
    pub source: LyricsSource,
    pub plain: Option<String>,
    pub synced: Option<String>,
    pub lyricsfile: Option<String>,
}

/// Tags du fichier puis `.lrc` posé à côté ; une version synchronisée passe avant une
/// version en texte brut, d'où qu'elle vienne. Un `.lyricsfile.yaml` s'y ajoute, ou suffit seul.
pub fn read_local_lyrics(audio_path: &str) -> Option<LocalLyrics> {
    let lyricsfile = sidecar::read_sidecar_lyricsfile(audio_path);
    with_lyricsfile(choose(embedded::read_embedded_lyrics(audio_path), sidecar::read_sidecar_lrc(audio_path)), lyricsfile)
}

fn with_lyricsfile(found: Option<LocalLyrics>, lyricsfile: Option<String>) -> Option<LocalLyrics> {
    match found {
        Some(found) => Some(LocalLyrics { lyricsfile, ..found }),
        None => {
            let doc = lyricsfile.as_deref().and_then(crate::helper::lyricsfile::parse_lyricsfile)?;
            (!doc.lines.is_empty() || doc.plain.is_some()).then(|| LocalLyrics { source: LyricsSource::Sidecar, plain: doc.plain, synced: None, lyricsfile })
        }
    }
}

fn choose(embedded: Option<String>, sidecar: Option<String>) -> Option<LocalLyrics> {
    let found = [(LyricsSource::Embedded, embedded), (LyricsSource::Sidecar, sidecar)];
    let found: Vec<_> = found.into_iter().filter_map(|(s, t)| t.map(|t| (s, t))).collect();
    let synced = found.iter().position(|(_, t)| sidecar::has_synced_timestamps(t));
    let (source, text) = found.into_iter().nth(synced.unwrap_or(0))?;
    Some(match synced {
        Some(_) => LocalLyrics { source, plain: None, synced: Some(text), lyricsfile: None },
        None => LocalLyrics { source, plain: Some(text), synced: None, lyricsfile: None },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const LRC: &str = "[00:01.00] Un\n[00:02.00] Deux";

    #[test]
    fn the_tags_come_before_the_lrc_file() {
        let got = choose(Some(LRC.into()), Some("[00:05.00] Autre".into())).unwrap();
        assert_eq!(got, LocalLyrics { source: LyricsSource::Embedded, plain: None, synced: Some(LRC.into()), lyricsfile: None });
    }

    #[test]
    fn a_synced_lrc_file_beats_plain_text_in_the_tags() {
        let got = choose(Some("Un\nDeux".into()), Some(LRC.into())).unwrap();
        assert_eq!(got, LocalLyrics { source: LyricsSource::Sidecar, plain: None, synced: Some(LRC.into()), lyricsfile: None });
    }

    #[test]
    fn plain_text_is_kept_when_nothing_is_synced() {
        let got = choose(Some("Un\nDeux".into()), None).unwrap();
        assert_eq!(got, LocalLyrics { source: LyricsSource::Embedded, plain: Some("Un\nDeux".into()), synced: None, lyricsfile: None });
        assert_eq!(choose(None, None), None);
    }

    const WORDS: &str = "version: '1.0'\nmetadata: {title: T, artist: A}\nlines:\n  - text: Un\n    start_ms: 1000\n    words:\n      - {text: Un, start_ms: 1000}\n";

    #[test]
    fn a_lyricsfile_alone_is_enough() {
        let got = with_lyricsfile(None, Some(WORDS.into())).unwrap();
        assert_eq!((got.source, got.synced, got.lyricsfile.as_deref()), (LyricsSource::Sidecar, None, Some(WORDS)));
        assert_eq!(with_lyricsfile(None, None), None);
    }

    #[test]
    fn a_lyricsfile_joins_the_lrc_file() {
        let got = with_lyricsfile(choose(None, Some(LRC.into())), Some(WORDS.into())).unwrap();
        assert_eq!((got.synced.as_deref(), got.lyricsfile.as_deref()), (Some(LRC), Some(WORDS)));
    }
}
