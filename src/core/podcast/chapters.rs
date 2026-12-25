//! Chapitres d'un épisode : fichier JSON (Podcasting 2.0), liste du flux (Podlove) ou ceux du fichier
//! (ID3 CHAP, liste Nero du MP4, CHAPTERxxx de Vorbis, lus par karbon-audio).

use std::io::{Read, Seek};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Chapter {
    /// Secondes depuis le début de l'épisode.
    pub start: f64,
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
}

/// Rangés dans l'ordre, doublons de début retirés ; moins de deux chapitres n'en font pas.
pub fn tidy(mut list: Vec<Chapter>) -> Vec<Chapter> {
    list.retain(|c| c.start.is_finite() && c.start >= 0.0);
    list.sort_by(|a, b| a.start.total_cmp(&b.start));
    list.dedup_by(|b, a| (b.start - a.start).abs() < 0.5);
    if list.len() < 2 {
        list.clear();
    }
    list
}

/// `{"chapters": [{"startTime": 0, "title": "…", "url": "…", "toc": false}]}` ; `toc: false` = caché de la liste.
pub fn parse_json(body: &str) -> Vec<Chapter> {
    #[derive(Deserialize)]
    struct File {
        #[serde(default)]
        chapters: Vec<Entry>,
    }
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Entry {
        start_time: f64,
        #[serde(default)]
        title: Option<String>,
        #[serde(default)]
        url: Option<String>,
        #[serde(default)]
        toc: Option<bool>,
    }
    let Ok(file) = serde_json::from_str::<File>(body) else { return Vec::new() };
    tidy(
        file.chapters
            .into_iter()
            .filter(|e| e.toc != Some(false))
            .map(|e| Chapter { start: e.start_time, title: e.title.unwrap_or_default().trim().to_string(), url: web_url(e.url) })
            .collect(),
    )
}

/// `01:02:03.500`, `02:03`, `123.5` → secondes.
pub fn parse_time(raw: &str) -> Option<f64> {
    let mut total = 0.0;
    for part in raw.trim().split(':') {
        let v: f64 = part.trim().parse().ok()?;
        total = total * 60.0 + v;
    }
    (total >= 0.0).then_some(total)
}

/// Lien de chapitre : site web seulement.
pub fn web_url(url: Option<String>) -> Option<String> {
    url.map(|u| u.trim().to_string()).filter(|u| u.starts_with("https://") || u.starts_with("http://"))
}

/// Chapitres du fichier. `None` : fichier illisible ou incomplet.
pub fn from_reader(reader: impl Read + Seek) -> Option<Vec<Chapter>> {
    let found = karbon_audio::tags::read_chapters_from(reader).ok()?;
    Some(tidy(
        found
            .into_iter()
            .map(|c| Chapter { start: c.start_seconds, title: c.title.unwrap_or_default().trim().to_string(), url: web_url(c.url) })
            .collect(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_chapters_skip_hidden_ones_and_sort() {
        let body = r#"{"version":"1.2.0","chapters":[
            {"startTime": 120.5, "title": "Le sujet", "url": "https://ex.com"},
            {"startTime": 0, "title": "Intro"},
            {"startTime": 60, "title": "Pub", "toc": false},
            {"startTime": 300, "title": "Fin", "url": "javascript:alert(1)"}]}"#;
        let c = parse_json(body);
        assert_eq!(c.iter().map(|c| c.title.as_str()).collect::<Vec<_>>(), ["Intro", "Le sujet", "Fin"]);
        assert_eq!(c[1].url.as_deref(), Some("https://ex.com"));
        assert_eq!(c[2].url, None);
        assert!(parse_json("pas du json").is_empty());
    }

    #[test]
    fn times_and_single_chapter() {
        assert_eq!(parse_time("01:02:03.500"), Some(3723.5));
        assert_eq!(parse_time("02:03"), Some(123.0));
        assert_eq!(parse_time("abc"), None);
        assert!(tidy(vec![Chapter { start: 0.0, title: "Seul".into(), url: None }]).is_empty());
    }

    /// Trames CHAP d'un MP3 (ID3v2.4), titre et lien de chaque chapitre.
    #[test]
    fn id3_chapters_are_read_with_title_and_link() {
        let frame = |id: &str, body: &[u8]| {
            let mut out = id.as_bytes().to_vec();
            out.extend([21, 14, 7, 0].map(|s| (body.len() >> s) as u8 & 0x7F));
            out.extend([0, 0]);
            out.extend_from_slice(body);
            out
        };
        let chap = |id: &str, start: u32, title: &str, url: Option<&str>| {
            let mut body = id.as_bytes().to_vec();
            body.push(0);
            for v in [start, start + 1000, u32::MAX, u32::MAX] {
                body.extend(v.to_be_bytes());
            }
            body.extend(frame("TIT2", &[&[3u8][..], title.as_bytes()].concat()));
            if let Some(url) = url {
                body.extend(frame("WXXX", &[&[3u8, 0][..], url.as_bytes()].concat()));
            }
            frame("CHAP", &body)
        };
        let frames = [chap("c1", 0, "Intro", None), chap("c2", 90_500, "Le sujet", Some("https://ex.com"))].concat();
        let mut file = b"ID3\x04\0\0".to_vec();
        file.extend([21, 14, 7, 0].map(|s| (frames.len() >> s) as u8 & 0x7F));
        file.extend(frames);
        file.extend(crate::core::audio_metadata::test_mp3::audio_frames());
        let list = from_reader(std::io::Cursor::new(file)).unwrap();
        assert_eq!(list.iter().map(|c| (c.start, c.title.as_str())).collect::<Vec<_>>(), [(0.0, "Intro"), (90.5, "Le sujet")]);
        assert_eq!(list[1].url.as_deref(), Some("https://ex.com"));
    }
}
