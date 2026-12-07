//! Paroles au format Lyricsfile (YAML, brouillon 1.0) : lignes et mots horodatés en ms.

use serde::Deserialize;

use crate::models::player::{LyricLine, LyricWord};

/// Taille au-delà de laquelle un document n'est pas lu (un morceau pèse quelques dizaines de Ko).
const MAX_BYTES: usize = 2 * 1024 * 1024;
/// Durée prêtée au dernier mot quand rien ne dit quand il finit.
const LAST_WORD_MS: f64 = 1000.;

/// Un Lyricsfile lu : ses lignes (avec leurs mots) et son texte brut.
#[derive(Debug, Default, PartialEq)]
pub struct Lyricsfile {
    pub lines: Vec<LyricLine>,
    pub plain: Option<String>,
}

impl Lyricsfile {
    /// Au moins une ligne est chantée mot à mot.
    pub fn has_words(&self) -> bool {
        self.lines.iter().any(|l| !l.words.is_empty())
    }
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Version {
    Text(String),
    Number(f64),
}

#[derive(Deserialize)]
struct Document {
    version: Version,
    #[serde(default)]
    metadata: Metadata,
    #[serde(default)]
    lines: Vec<Line>,
    plain: Option<String>,
}

#[derive(Deserialize, Default)]
struct Metadata {
    #[serde(default)]
    instrumental: bool,
}

#[derive(Deserialize)]
struct Line {
    #[serde(default)]
    text: String,
    start_ms: u64,
    end_ms: Option<u64>,
    #[serde(default)]
    words: Vec<Word>,
}

#[derive(Deserialize)]
struct Word {
    #[serde(default)]
    text: String,
    start_ms: u64,
    end_ms: Option<u64>,
}

/// Lit un Lyricsfile 1.0 ; `None` pour une autre version, un document illisible ou trop gros.
pub fn parse_lyricsfile(content: &str) -> Option<Lyricsfile> {
    if content.len() > MAX_BYTES {
        return None;
    }
    let doc: Document = serde_saphyr::from_str(content).ok()?;
    let supported = match &doc.version {
        Version::Text(v) => v.trim() == "1.0",
        Version::Number(v) => *v == 1.,
    };
    if !supported {
        return None;
    }
    if doc.metadata.instrumental {
        return Some(Lyricsfile::default());
    }
    let mut lines: Vec<&Line> = doc.lines.iter().collect();
    lines.sort_by_key(|l| l.start_ms);
    let starts: Vec<f64> = lines.iter().map(|l| l.start_ms as f64).collect();
    let lines = lines
        .iter()
        .enumerate()
        .map(|(i, line)| {
            let at = line.start_ms as f64;
            // Fin de la ligne : la sienne, sinon le début de la suivante.
            let line_end = line.end_ms.map(|e| e as f64).or_else(|| starts.get(i + 1).copied()).filter(|e| *e > at);
            let mut words: Vec<&Word> = line.words.iter().collect();
            words.sort_by_key(|w| w.start_ms);
            let words = words
                .iter()
                .enumerate()
                .map(|(j, w)| {
                    let at = w.start_ms as f64;
                    let end = w
                        .end_ms
                        .map(|e| e as f64)
                        .or_else(|| words.get(j + 1).map(|n| n.start_ms as f64))
                        .or(line_end)
                        .filter(|e| *e > at)
                        .unwrap_or(at + LAST_WORD_MS);
                    LyricWord { at, end, text: w.text.clone() }
                })
                .collect::<Vec<_>>();
            // Texte de la ligne : le sien, sinon ses mots mis bout à bout.
            let text = if line.text.trim().is_empty() { words.iter().map(|w| w.text.as_str()).collect::<String>().trim().to_string() } else { line.text.trim().to_string() };
            LyricLine { at, text, words, ..Default::default() }
        })
        .collect();
    Some(Lyricsfile { lines, plain: doc.plain.filter(|p| !p.trim().is_empty()) })
}

#[cfg(test)]
mod tests {
    use super::*;

    const SPEC: &str = "version: '1.0'\n\nmetadata:\n  title: 'Example Song'\n  artist: 'Example Artist'\n  language: 'en'\n  instrumental: false\n\nlines:\n  - text: 'Hello world'\n    start_ms: 1200\n    end_ms: 2800\n    words:\n      - text: 'Hello '\n        start_ms: 1200\n        end_ms: 1900\n      - text: 'world'\n        start_ms: 1900\n        end_ms: 2800\n\nplain: |\n  Hello world\n";

    #[test]
    fn the_example_of_the_specification_is_read() {
        let got = parse_lyricsfile(SPEC).unwrap();
        assert!(got.has_words());
        assert_eq!(got.plain.as_deref(), Some("Hello world\n"));
        let line = &got.lines[0];
        assert_eq!((line.at, line.text.as_str()), (1200., "Hello world"));
        let words: Vec<_> = line.words.iter().map(|w| (w.at, w.end, w.text.as_str())).collect();
        assert_eq!(words, vec![(1200., 1900., "Hello "), (1900., 2800., "world")]);
    }

    #[test]
    fn a_missing_end_comes_from_the_next_word_then_the_next_line() {
        let doc = "version: '1.0'\nmetadata: {title: T, artist: A}\nlines:\n  - text: Un deux\n    start_ms: 1000\n    words:\n      - {text: 'Un ', start_ms: 1000}\n      - {text: deux, start_ms: 1500}\n  - text: Trois\n    start_ms: 4000\n";
        let got = parse_lyricsfile(doc).unwrap();
        let ends: Vec<f64> = got.lines[0].words.iter().map(|w| w.end).collect();
        assert_eq!(ends, vec![1500., 4000.]);
        assert!(got.lines[1].words.is_empty());
    }

    #[test]
    fn lines_without_words_are_line_synced() {
        let doc = "version: \"1.0\"\nmetadata:\n  title: T\n  artist: A\nlines:\n  - text: Un\n    start_ms: 2000\n  - text: Deux\n    start_ms: 1000\n";
        let got = parse_lyricsfile(doc).unwrap();
        assert!(!got.has_words());
        let lines: Vec<_> = got.lines.iter().map(|l| (l.at, l.text.as_str())).collect();
        assert_eq!(lines, vec![(1000., "Deux"), (2000., "Un")]);
    }

    #[test]
    fn another_version_or_a_broken_document_is_refused() {
        assert_eq!(parse_lyricsfile("version: '2.0'\nmetadata: {title: T, artist: A}\n"), None);
        assert_eq!(parse_lyricsfile("lines: [\n"), None);
        assert_eq!(parse_lyricsfile("[00:01.00] Un"), None);
        assert!(parse_lyricsfile("version: 1.0\nmetadata: {title: T, artist: A}\n").is_some());
    }

    #[test]
    fn an_instrumental_has_no_lines() {
        let doc = "version: '1.0'\nmetadata: {title: T, artist: A, instrumental: true}\nlines:\n  - {text: X, start_ms: 0}\n";
        assert_eq!(parse_lyricsfile(doc), Some(Lyricsfile::default()));
    }
}
