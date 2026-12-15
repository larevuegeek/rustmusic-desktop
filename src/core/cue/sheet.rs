//! Lecture d'une feuille CUE : tolérante sur la forme, muette sur ce qu'elle ne connaît pas.

use super::model::{Sheet, SheetTrack, FRAMES_PER_SECOND};
use crate::helper::string::legacy_codepage;

/// Fichier `.cue` : BOM, sinon UTF-8, sinon un vieux code page Windows.
pub fn parse_bytes(bytes: &[u8]) -> Sheet {
    if let Some((encoding, _)) = encoding_rs::Encoding::for_bom(bytes) {
        return parse(&encoding.decode(bytes).0);
    }
    if let Ok(text) = std::str::from_utf8(bytes) {
        return parse(text);
    }
    // Un octet, un caractère : seuls les textes servent à deviner le code page, pas les mots-clés.
    let text: String = bytes.iter().map(|&b| char::from(b)).collect();
    let mut sheet = parse(&text);
    legacy_codepage::repair_fields(text_fields(&mut sheet));
    sheet
}

pub fn parse(text: &str) -> Sheet {
    let mut sheet = Sheet::default();
    for line in text.trim_start_matches('\u{feff}').split(['\n', '\r']) {
        let (command, rest) = split_word(line);
        match command.to_ascii_uppercase().as_str() {
            "FILE" => sheet.files.push(file_name(rest)),
            "TRACK" => {
                let (number, kind) = split_word(rest);
                let file = sheet.files.len().saturating_sub(1);
                sheet.tracks.push(SheetTrack {
                    number: number.parse().unwrap_or(0),
                    audio: kind.trim().eq_ignore_ascii_case("AUDIO"),
                    file,
                    ..Default::default()
                });
            }
            "INDEX" => {
                let (number, time) = split_word(rest);
                let file = sheet.files.len().saturating_sub(1);
                let Some(track) = sheet.tracks.last_mut() else { continue };
                match number.parse::<u32>() {
                    Ok(0) => track.index0 = parse_time(time),
                    // L'INDEX 00 peut être à la fin du fichier précédent : l'INDEX 01 décide.
                    Ok(1) => (track.index1, track.file) = (parse_time(time), file),
                    _ => {}
                }
            }
            "PREGAP" => {
                if let Some(track) = sheet.tracks.last_mut() {
                    track.pregap = parse_time(rest);
                }
            }
            "TITLE" => set(&mut sheet, value(rest), |s| &mut s.title, |t| &mut t.title),
            "PERFORMER" => set(&mut sheet, value(rest), |s| &mut s.performer, |t| &mut t.performer),
            "SONGWRITER" => set(&mut sheet, value(rest), |s| &mut s.songwriter, |t| &mut t.songwriter),
            "ISRC" => {
                if let Some(track) = sheet.tracks.last_mut() {
                    track.isrc = value(rest);
                }
            }
            // Les REM d'une piste (gain, etc.) ne remplacent pas ceux de l'album.
            "REM" if sheet.tracks.is_empty() => remark(&mut sheet, rest),
            _ => {}
        }
    }
    sheet
}

fn remark(sheet: &mut Sheet, rest: &str) {
    let (key, rest) = split_word(rest);
    let Some(text) = value(rest) else { return };
    match key.to_ascii_uppercase().as_str() {
        "DATE" | "YEAR" => sheet.date = Some(text),
        "GENRE" => sheet.genre = Some(text),
        "COMMENT" => sheet.comment = Some(text),
        "DISCNUMBER" => {
            let mut parts = text.split('/').map(|n| n.trim().parse().ok());
            sheet.disc_number = parts.next().flatten();
            sheet.total_discs = parts.next().flatten().or(sheet.total_discs);
        }
        "TOTALDISCS" | "DISCTOTAL" => sheet.total_discs = text.parse().ok(),
        _ => {}
    }
}

/// Avant la première piste, le champ est celui de l'album ; ensuite, celui de la piste en cours.
fn set(
    sheet: &mut Sheet,
    text: Option<String>,
    album: impl Fn(&mut Sheet) -> &mut Option<String>,
    track: impl Fn(&mut SheetTrack) -> &mut Option<String>,
) {
    match sheet.tracks.last_mut() {
        Some(t) => *track(t) = text,
        None => *album(sheet) = text,
    }
}

fn split_word(text: &str) -> (&str, &str) {
    let text = text.trim();
    text.split_once(char::is_whitespace).map_or((text, ""), |(word, rest)| (word, rest.trim()))
}

/// Valeur entre guillemets ou non ; les guillemets internes restent. Vide : `None`.
fn value(text: &str) -> Option<String> {
    let text = text.trim();
    let inner = text.strip_prefix('"').map_or(text, |t| t.strip_suffix('"').unwrap_or(t)).trim();
    (!inner.is_empty()).then(|| inner.to_string())
}

/// `"Album.flac" WAVE` ou `Album de 2001.wav WAVE` → le nom seul.
fn file_name(text: &str) -> String {
    let text = text.trim();
    if let Some(rest) = text.strip_prefix('"') {
        return rest.rsplit_once('"').map_or(rest, |(name, _)| name).trim().to_string();
    }
    text.rsplit_once(char::is_whitespace).map_or(text, |(name, _)| name).trim().to_string()
}

/// `mm:ss:ff` en trames ; les minutes peuvent dépasser 99.
fn parse_time(text: &str) -> Option<u64> {
    let mut parts = text.trim().split(':').map(|n| n.trim().parse::<u64>().ok());
    let (minutes, seconds, frames) = (parts.next()??, parts.next()??, parts.next()??);
    if parts.next().is_some() || seconds >= 60 || frames >= FRAMES_PER_SECOND {
        return None;
    }
    minutes.checked_mul(60)?.checked_add(seconds)?.checked_mul(FRAMES_PER_SECOND)?.checked_add(frames)
}

fn text_fields(sheet: &mut Sheet) -> Vec<&mut String> {
    let album = [&mut sheet.title, &mut sheet.performer, &mut sheet.songwriter, &mut sheet.genre, &mut sheet.comment];
    let tracks = sheet.tracks.iter_mut().flat_map(|t| [&mut t.title, &mut t.performer, &mut t.songwriter]);
    album.into_iter().chain(tracks).flatten().chain(sheet.files.iter_mut()).collect()
}
