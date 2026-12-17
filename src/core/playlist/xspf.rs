//! Listes .xspf (VLC) : lecture des emplacements (`<location>`) dans `<trackList>`.

use std::path::{Path, PathBuf};

use super::m3u;

/// Chemins des morceaux d'une liste XSPF, dans l'ordre ; les relatifs sont résolus depuis `base`.
/// Les adresses web (radios) sont ignorées.
pub fn parse(text: &str, base: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut rest = text.trim_start_matches('\u{feff}');

    while let Some(track_start) = find_tag_open(rest, "track") {
        let after_open = &rest[track_start..];
        let Some(track_end) = find_tag_close(after_open, "track") else { break };
        let block = &after_open[..track_end];
        if let Some(raw_loc) = extract_tag_text(block, "location") {
            let unescaped = decode_xml_text(raw_loc.trim());
            if !unescaped.is_empty() {
                if let Some(path) = m3u::resolve(&unescaped, base) {
                    out.push(path);
                }
            }
        }
        rest = &after_open[track_end..];
    }

    out
}

fn find_tag_open(haystack: &str, tag: &str) -> Option<usize> {
    let open = format!("<{tag}");
    let mut offset = 0;
    while let Some(pos) = haystack[offset..].find(&open) {
        let idx = offset + pos;
        let after = idx + open.len();
        if let Some(next_ch) = haystack[after..].chars().next() {
            if next_ch == '>' || next_ch.is_whitespace() {
                if let Some(gt) = haystack[after..].find('>') {
                    return Some(after + gt + 1);
                }
                return None;
            }
        }
        offset = after;
    }
    None
}

fn find_tag_close(haystack: &str, tag: &str) -> Option<usize> {
    let close = format!("</{tag}>");
    haystack.find(&close)
}

fn extract_tag_text<'a>(block: &'a str, tag: &str) -> Option<&'a str> {
    let start = find_tag_open(block, tag)?;
    let tail = &block[start..];
    let end = find_tag_close(tail, tag)?;
    Some(&tail[..end])
}

fn decode_xml_text(raw: &str) -> String {
    let inner = raw
        .strip_prefix("<![CDATA[")
        .and_then(|s| s.strip_suffix("]]>"))
        .unwrap_or(raw);

    let mut out = String::with_capacity(inner.len());
    let mut rest = inner;
    while let Some(amp) = rest.find('&') {
        out.push_str(&rest[..amp]);
        let after_amp = &rest[amp + 1..];
        if let Some(semi) = after_amp.find(';') {
            let entity = &after_amp[..semi];
            let decoded = match entity {
                "amp" => Some('&'),
                "lt" => Some('<'),
                "gt" => Some('>'),
                "quot" => Some('"'),
                "apos" => Some('\''),
                _ if entity.starts_with("#x") || entity.starts_with("#X") => {
                    u32::from_str_radix(&entity[2..], 16).ok().and_then(char::from_u32)
                }
                _ if entity.starts_with('#') => {
                    entity[1..].parse::<u32>().ok().and_then(char::from_u32)
                }
                _ => None,
            };
            if let Some(ch) = decoded {
                out.push(ch);
                rest = &after_amp[semi + 1..];
                continue;
            }
        }
        out.push('&');
        rest = after_amp;
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_vlc_xspf_tracks_and_skips_streams() {
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<playlist xmlns="http://xspf.org/ns/0/" version="1">
  <title>My Mix</title>
  <trackList>
    <track>
      <location>file:///C:/Music/Artist%20%26%20Band/01%20Track.flac</location>
      <title>Track 1</title>
    </track>
    <track>
      <location>../Other/02%20Song.mp3</location>
    </track>
    <track>
      <location>https://radio.example/stream.mp3</location>
    </track>
    <track>
      <location>file:///mnt/music/A%20&amp;%20B.wav</location>
    </track>
  </trackList>
</playlist>"#;

        let got = parse(xml, Path::new("/playlists"));
        assert_eq!(got.len(), 3);
        assert_eq!(got[0], PathBuf::from("C:/Music/Artist & Band/01 Track.flac"));
        assert_eq!(got[1], Path::new("/playlists").join("..").join("Other").join("02%20Song.mp3"));
        assert_eq!(got[2], PathBuf::from("/mnt/music/A & B.wav"));
    }
}
