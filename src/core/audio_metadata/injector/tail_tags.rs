//! Tags de fin d'un MP3 : bloc APE (mp3gain, foobar) puis ID3v1. À l'écriture, l'ID3v2 reprend
//! d'abord ce qu'eux seuls portaient, puis ils sont accordés : un champ vidé ne revient pas.

use crate::core::audio_metadata::injector::edit::{FieldEdit, ImagePlan, TagEdit};
use crate::core::audio_metadata::tag_format::id3v2::id3v1_genre_name;
use crate::entity::audio::audio_tags::AudioTags;
use crate::helper::string::string::normalize_year;

#[cfg(test)]
mod tests;

const ID3V1_LEN: usize = 128;
/// En-tête et pied d'un bloc APE.
const APE_EDGE: usize = 32;
const APE_HAS_HEADER: u32 = 0x8000_0000;

struct ApeItem {
    flags: u32,
    key: String,
    value: Vec<u8>,
}

struct ApeBlock {
    version: u32,
    has_header: bool,
    items: Vec<ApeItem>,
}

pub struct TailTags {
    /// Longueur des deux blocs en fin de fichier.
    len: usize,
    ape: Option<ApeBlock>,
    id3v1: Option<Vec<u8>>,
}

impl TailTags {
    pub fn read(audio: &[u8]) -> Self {
        let id3v1 = audio.len().checked_sub(ID3V1_LEN).map(|start| &audio[start..]).filter(|block| is_id3v1(block));
        let before = audio.len() - id3v1.map_or(0, <[u8]>::len);
        let (ape_len, ape) = ApeBlock::read(&audio[..before]).map_or((0, None), |(len, block)| (len, Some(block)));
        Self { len: audio.len() - before + ape_len, ape, id3v1: id3v1.map(<[u8]>::to_vec) }
    }

    pub fn len(&self) -> usize {
        self.len
    }

    /// `edit`, plus les champs absents de l'ID3v2 (`head`) que seuls ces blocs portent.
    pub fn complete(&self, edit: &TagEdit, head: &AudioTags) -> TagEdit {
        let mut edit = edit.clone();
        fill(&mut edit.title, &head.title, || self.text("title", 3..33));
        fill(&mut edit.artist, &head.artist, || self.text("artist", 33..63));
        fill(&mut edit.album, &head.album, || self.text("album", 63..93));
        fill(&mut edit.year, &head.year, || normalize_year(self.text("year", 93..97)));
        fill(&mut edit.genre, &head.genre, || self.ape_text("genre").or_else(|| self.id3v1_genre()));
        fill(&mut edit.album_artist, &head.album_artist, || self.ape_text("album artist"));
        fill(&mut edit.composer, &head.composer, || self.ape_text("composer"));
        let (track, tracks) = self.ape_pair("track");
        let (disc, discs) = self.ape_pair("disc");
        fill_number(&mut edit.track_number, head.track_number, track.or_else(|| self.id3v1_track()));
        fill_number(&mut edit.total_tracks, head.total_tracks, tracks);
        fill_number(&mut edit.disc_number, head.disc_number, disc);
        fill_number(&mut edit.total_discs, head.total_discs, discs);
        edit
    }

    /// Les blocs accordés au nouvel ID3v2 (`head`) : l'APE perd les champs modifiés, l'ID3v1 est réécrit.
    pub fn rewritten(mut self, edit: &TagEdit, head: &AudioTags) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.len);
        if let Some(ape) = &mut self.ape {
            ape.items.retain(|item| !is_changed(&item.key.to_ascii_lowercase(), edit));
            if !ape.items.is_empty() {
                ape.write(&mut out);
            }
        }
        if let Some(block) = &mut self.id3v1 {
            sync_id3v1(block, edit, head);
            out.extend_from_slice(block);
        }
        out
    }

    fn text(&self, ape_key: &str, id3v1: std::ops::Range<usize>) -> Option<String> {
        self.ape_text(ape_key).or_else(|| self.id3v1.as_ref().and_then(|block| latin1(&block[id3v1])))
    }

    fn ape_text(&self, key: &str) -> Option<String> {
        let item = self.ape.as_ref()?.items.iter().find(|item| item.key.eq_ignore_ascii_case(key) && item.flags & 6 == 0)?;
        let text = String::from_utf8_lossy(&item.value).split('\0').filter(|value| !value.trim().is_empty()).collect::<Vec<_>>().join("; ");
        (!text.is_empty()).then_some(text)
    }

    /// « 3/12 » : numéro et total, 0 valant absence.
    fn ape_pair(&self, key: &str) -> (Option<u16>, Option<u16>) {
        let text = self.ape_text(key).unwrap_or_default();
        let mut parts = text.split('/').map(|part| part.trim().parse().ok().filter(|&number| number > 0));
        (parts.next().flatten(), parts.next().flatten())
    }

    fn id3v1_track(&self) -> Option<u16> {
        let block = self.id3v1.as_ref()?;
        (block[125] == 0 && block[126] != 0).then_some(u16::from(block[126]))
    }

    /// Le genre 0 (« Blues ») d'un bloc entièrement vide n'a pas été choisi.
    fn id3v1_genre(&self) -> Option<String> {
        let block = self.id3v1.as_ref()?;
        let empty = block[3..].iter().all(|&byte| byte == 0 || byte == b' ');
        id3v1_genre_name(block[127]).filter(|_| !empty).map(str::to_string)
    }
}

fn fill(field: &mut FieldEdit<String>, head: &Option<String>, tail: impl FnOnce() -> Option<String>) {
    if !field.is_change() && head.as_deref().is_none_or(|text| text.trim().is_empty()) {
        if let Some(value) = tail() {
            *field = FieldEdit::Set(value);
        }
    }
}

fn fill_number(field: &mut FieldEdit<u16>, head: Option<u16>, tail: Option<u16>) {
    if !field.is_change() && head.unwrap_or(0) == 0 {
        if let Some(value) = tail {
            *field = FieldEdit::Set(value);
        }
    }
}

/// Le champ de cette clé APE (en minuscules) est-il modifié ?
fn is_changed(key: &str, edit: &TagEdit) -> bool {
    match key {
        "title" => edit.title.is_change(),
        "artist" => edit.artist.is_change(),
        "album" => edit.album.is_change(),
        "album artist" | "albumartist" => edit.album_artist.is_change(),
        "year" | "record date" => edit.year.is_change(),
        "genre" => edit.genre.is_change(),
        "comment" => edit.comment.is_change(),
        "composer" => edit.composer.is_change(),
        "track" => edit.track_number.is_change() || edit.total_tracks.is_change(),
        "disc" => edit.disc_number.is_change() || edit.total_discs.is_change(),
        "cover art (front)" => edit.images.is_change(),
        key => key.starts_with("cover art") && matches!(edit.images, ImagePlan::Replace(_)),
    }
}

/// Signature `TAG`, sauf au milieu d'un en-tête `APETAGEX` (bloc APE de 131 octets).
fn is_id3v1(block: &[u8]) -> bool {
    block.starts_with(b"TAG") && !block.starts_with(b"TAGEX\xD0\x07\0\0") && !block.starts_with(b"TAGEX\xE8\x03\0\0")
}

fn latin1(field: &[u8]) -> Option<String> {
    let text: String = field.iter().take_while(|&&byte| byte != 0).map(|&byte| char::from(byte)).collect();
    let text = text.trim_end();
    (!text.is_empty()).then(|| text.to_string())
}

/// Réécrit l'ID3v1 depuis les valeurs finales : champs fixes, ISO-8859-1, tronqués.
fn sync_id3v1(block: &mut [u8], edit: &TagEdit, tags: &AudioTags) {
    fn put(field: &mut [u8], value: Option<&str>) {
        field.fill(0);
        for (slot, ch) in field.iter_mut().zip(value.unwrap_or_default().chars()) {
            *slot = u8::try_from(u32::from(ch)).unwrap_or(b'?');
        }
    }

    put(&mut block[3..33], tags.title.as_deref());
    put(&mut block[33..63], tags.artist.as_deref());
    put(&mut block[63..93], tags.album.as_deref());
    put(&mut block[93..97], tags.year.as_deref());

    // ID3v1.1 : un zéro puis le numéro de piste, à la fin du commentaire.
    let track = tags.track_number.and_then(|track| u8::try_from(track).ok()).filter(|&track| track > 0);
    // Commentaire absent de l'ID3v2 et non modifié : celui du bloc reste.
    if tags.comment.is_some() || edit.comment.is_change() {
        let end = if track.is_some() { 125 } else { 127 };
        put(&mut block[97..end], tags.comment.as_deref());
    }
    match track {
        Some(track) => (block[125], block[126]) = (0, track),
        None if block[125] == 0 => block[126] = 0,
        None => {}
    }
    // Liste de genres figée : on ne réécrit pas un nom sans équivalent, mais un genre vidé part.
    if tags.genre.is_none() {
        block[127] = 255;
    }
}

impl ApeBlock {
    /// Le bloc qui finit `audio`, et sa longueur ; `None` s'il n'y en a pas ou s'il est abîmé.
    fn read(audio: &[u8]) -> Option<(usize, Self)> {
        let footer = &audio[audio.len().checked_sub(APE_EDGE)?..];
        if !footer.starts_with(b"APETAGEX") {
            return None;
        }
        let word = |at: usize| u32::from_le_bytes([footer[at], footer[at + 1], footer[at + 2], footer[at + 3]]);
        let (version, size, count, flags) = (word(8), word(12) as usize, word(16), word(20));
        let has_header = version >= 2000 && flags & APE_HAS_HEADER != 0;
        let len = size + if has_header { APE_EDGE } else { 0 };
        if size < APE_EDGE || len > audio.len() {
            return None;
        }

        let mut rest = &audio[audio.len() - size..audio.len() - APE_EDGE];
        let mut items = Vec::new();
        for _ in 0..count {
            let (head, after) = rest.split_at_checked(8)?;
            let value_len = u32::from_le_bytes(head[..4].try_into().ok()?) as usize;
            let item_flags = u32::from_le_bytes(head[4..].try_into().ok()?);
            let key_len = after.iter().position(|&byte| byte == 0)?;
            let (value, next) = after[key_len + 1..].split_at_checked(value_len)?;
            items.push(ApeItem { flags: item_flags, key: String::from_utf8_lossy(&after[..key_len]).into_owned(), value: value.to_vec() });
            rest = next;
        }
        Some((len, Self { version, has_header, items }))
    }

    fn write(&self, out: &mut Vec<u8>) {
        let mut body = Vec::new();
        for item in &self.items {
            body.extend((item.value.len() as u32).to_le_bytes());
            body.extend(item.flags.to_le_bytes());
            body.extend_from_slice(item.key.as_bytes());
            body.push(0);
            body.extend_from_slice(&item.value);
        }
        let header_flag = if self.has_header { APE_HAS_HEADER } else { 0 };
        let edge = |flags: u32| {
            let mut edge = b"APETAGEX".to_vec();
            for value in [self.version, (body.len() + APE_EDGE) as u32, self.items.len() as u32, flags] {
                edge.extend(value.to_le_bytes());
            }
            edge.resize(APE_EDGE, 0);
            edge
        };
        if self.has_header {
            // Bit 29 : c'est l'en-tête, pas le pied.
            out.extend(edge(header_flag | 0x2000_0000));
        }
        out.extend_from_slice(&body);
        out.extend(edge(header_flag));
    }
}
