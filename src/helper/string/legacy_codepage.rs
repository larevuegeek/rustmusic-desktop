//! Tags écrits dans un code page Windows mais annoncés en ISO-8859-1 (vieux logiciels de
//! tags, ID3v2 « encodage 0 », chunks INFO) : « Fina³ » pour « Finał » (Windows-1250),
//! « Êèíî » pour « Кино » (Windows-1251), « Don\u{92}t » pour « Don’t » (Windows-1252).
//!
//! Lu en ISO-8859-1, chaque octet est devenu le caractère de même valeur : les octets se
//! retrouvent sans perte et se relisent dans le bon code page. Le choix se fait une fois par
//! fichier (un logiciel de tags écrit tout dans le même) ; un texte qui sort de la plage
//! ISO-8859-1 est du vrai Unicode et reste tel quel.

use encoding_rs::{Encoding, WINDOWS_1250, WINDOWS_1251, WINDOWS_1252};

use crate::entity::audio::audio_tags::AudioTags;

/// Octets d'un texte lu en ISO-8859-1, s'il en porte un hors ASCII ; `None` sinon.
fn latin1_bytes(text: &str) -> Option<Vec<u8>> {
    let bytes: Option<Vec<u8>> = text.chars().map(|c| u8::try_from(u32::from(c)).ok()).collect();
    bytes.filter(|b| b.iter().any(|&x| x >= 0x80))
}

fn is_letter(b: u8) -> bool {
    b.is_ascii_alphabetic() || (b >= 0xC0 && b != 0xD7 && b != 0xF7)
}

/// Le code page des octets réunis des champs du fichier.
fn guess(bytes: &[u8]) -> &'static Encoding {
    // Cyrillique : presque toutes les lettres hors ASCII (« Êèíî Ãðóïïà êðîâè »).
    let letters = bytes.iter().filter(|&&b| is_letter(b) || b == 0xA8 || b == 0xB8).count();
    let high = bytes.iter().filter(|&&b| b >= 0xC0 || b == 0xA8 || b == 0xB8).count();
    if high >= 4 && high * 10 >= letters * 7 {
        return WINDOWS_1251;
    }
    // Europe centrale : ł (³) dans ou en fin de mot, ą (¹) et ż (¿) après une lettre, et les
    // octets ť, ź, Ť que Windows-1252 n'emploie pas.
    let at = |i: usize| bytes.get(i).copied();
    let central = (0..bytes.len()).any(|i| {
        let before = i.checked_sub(1).and_then(at).is_some_and(is_letter);
        let after = at(i + 1).is_some_and(is_letter);
        match bytes[i] {
            0xB3 => after || i.checked_sub(1).and_then(at).is_some_and(|b| b.is_ascii_lowercase() || b >= 0xDF),
            0xB9 | 0xBF => before,
            0x8D | 0x9D | 0x9F => true,
            _ => false,
        }
    });
    if central {
        WINDOWS_1250
    } else {
        WINDOWS_1252
    }
}

/// Relit dans leur code page Windows les champs texte d'un tag annoncé en ISO-8859-1.
pub fn repair_tags(tags: &mut AudioTags) {
    let mut fields: Vec<&mut String> = [
        &mut tags.title,
        &mut tags.artist,
        &mut tags.album,
        &mut tags.album_artist,
        &mut tags.composer,
        &mut tags.genre,
        &mut tags.comment,
        &mut tags.original_artist,
        &mut tags.publisher,
        &mut tags.copyright,
        &mut tags.conductor,
        &mut tags.lyricist,
        &mut tags.remix_artist,
        &mut tags.arranged_by,
        &mut tags.interpreted_by,
        &mut tags.mood,
        &mut tags.subtitle,
        &mut tags.lyrics,
        &mut tags.unsynchronised_lyrics,
    ]
    .into_iter()
    .filter_map(Option::as_mut)
    .collect();
    fields.extend(tags.custom_tags.iter_mut().map(|(_, v)| v));
    repair_fields(fields);
}

/// Comme `repair_tags`, pour des textes lus octet par octet (feuille CUE).
pub(crate) fn repair_fields(fields: Vec<&mut String>) {
    let found: Vec<(&mut String, Vec<u8>)> = fields.into_iter().filter_map(|f| latin1_bytes(f).map(|b| (f, b))).collect();
    if found.is_empty() {
        return;
    }
    let joined: Vec<u8> = found.iter().flat_map(|(_, b)| b.iter().copied().chain([b' '])).collect();
    let encoding = guess(&joined);
    for (field, bytes) in found {
        let (text, _) = encoding.decode_without_bom_handling(&bytes);
        *field = text.into_owned();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn repaired(fields: &[&str]) -> Vec<String> {
        let mut owned: Vec<String> = fields.iter().map(|s| s.to_string()).collect();
        repair_fields(owned.iter_mut().collect());
        owned
    }

    #[test]
    fn central_european_tags_are_read_as_windows_1250() {
        assert_eq!(
            repaired(&["Bez Braw Na Fina\u{B3}", "1000000 fanek nie mog\u{B3}o si\u{EA} my"]),
            ["Bez Braw Na Finał", "1000000 fanek nie mogło się my"]
        );
        assert_eq!(repaired(&["Mo\u{BF}e"]), ["Może"]);
        assert_eq!(repaired(&["P\u{F8}\u{ED}li\u{9A} \u{9E}lu\u{9D}ou\u{E8}k\u{FD}"]), ["Příliš žluťoučký"]);
    }

    #[test]
    fn cyrillic_tags_are_read_as_windows_1251() {
        assert_eq!(repaired(&["\u{CA}\u{E8}\u{ED}\u{EE}", "\u{C3}\u{F0}\u{F3}\u{EF}\u{EF}\u{E0}"]), ["Кино", "Группа"]);
    }

    #[test]
    fn windows_punctuation_is_restored() {
        assert_eq!(repaired(&["Don\u{92}t Stop", "c\u{9C}ur"]), ["Don’t Stop", "cœur"]);
    }

    #[test]
    fn real_latin1_and_unicode_stay_as_they_are() {
        let same = ["Café de Flore", "Björk", "Mötley Crüe", "Sigur Rós – Ágætis byrjun", "¿Qué pasa?", "E=MC²", "LOVE³", "Кино", "東京"];
        for s in same {
            assert_eq!(repaired(&[s]), [s], "{s}");
        }
    }
}
