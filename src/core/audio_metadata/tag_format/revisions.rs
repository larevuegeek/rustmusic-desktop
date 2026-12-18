//! Réunit les blocs de tags d'un fichier : chaque champ vient du meilleur bloc qui le porte.
//!
//! symphonia les rend séparés, ceux de fin de fichier (ID3v1, APE) avant l'ID3v2. Ordre :
//! tags propres au conteneur (Vorbis, MP4), ID3v2, APE, puis ID3v1 (30 caractères, latin-1).

use std::borrow::Cow;
use std::sync::Arc;

use symphonia::core::meta::well_known::{
    METADATA_ID_APEV1, METADATA_ID_APEV2, METADATA_ID_FLAC, METADATA_ID_ID3V1, METADATA_ID_ISOMP4, METADATA_ID_MATROSKA, METADATA_ID_VORBIS_COMMENT,
};
use symphonia::core::meta::{Metadata, MetadataRevision, RawTag, RawValue, StandardTag, Tag};

#[cfg(test)]
mod tests;

/// Les tags du fichier, tous blocs réunis. Un bloc unique est rendu tel quel, sans copie.
pub fn file_tags<'a>(metadata: &'a mut Metadata<'_>) -> Option<Cow<'a, MetadataRevision>> {
    let mut blocks = Vec::new();
    while let Some(block) = metadata.pop() {
        blocks.push(block);
    }
    let last = metadata.current()?;
    if blocks.is_empty() && last.info.metadata != METADATA_ID_ID3V1 {
        return Some(Cow::Borrowed(last));
    }
    blocks.push(last.clone());
    blocks.sort_by_key(rank);
    blocks.into_iter().map(flatten).reduce(complete).map(Cow::Owned)
}

fn rank(block: &MetadataRevision) -> u8 {
    match block.info.metadata {
        METADATA_ID_VORBIS_COMMENT | METADATA_ID_FLAC | METADATA_ID_ISOMP4 | METADATA_ID_MATROSKA => 0,
        METADATA_ID_APEV1 | METADATA_ID_APEV2 => 2,
        METADATA_ID_ID3V1 => 3,
        _ => 1,
    }
}

/// Tags et images de la piste ramenés au niveau du fichier, champs vides écartés.
fn flatten(mut block: MetadataRevision) -> MetadataRevision {
    for track in std::mem::take(&mut block.per_track) {
        block.media.tags.extend(track.metadata.tags);
        block.media.visuals.extend(track.metadata.visuals);
    }
    if block.info.metadata == METADATA_ID_ID3V1 {
        clean_id3v1(&mut block.media.tags);
    }
    block.media.tags.retain(|tag| !is_blank(tag));
    block
}

/// Ajoute à `best` les champs qui lui manquent.
fn complete(mut best: MetadataRevision, other: MetadataRevision) -> MetadataRevision {
    let known = best.media.tags.len();
    for tag in other.media.tags {
        if !best.media.tags[..known].iter().any(|found| same_field(found, &tag)) {
            best.media.tags.push(tag);
        }
    }
    if best.media.visuals.is_empty() {
        best.media.visuals = other.media.visuals;
    }
    best
}

fn same_field(a: &Tag, b: &Tag) -> bool {
    match (&a.std, &b.std) {
        (Some(a), Some(b)) => std::mem::discriminant(a) == std::mem::discriminant(b),
        (None, None) => free_name(&a.raw).eq_ignore_ascii_case(&free_name(&b.raw)),
        _ => false,
    }
}

/// `NOM` d'un tag libre : `NOM` (APE, Vorbis), `TXXX:NOM` ou `TXXX` et sa description (ID3).
fn free_name(raw: &RawTag) -> String {
    let described = raw.sub_fields.iter().flatten().next().filter(|_| raw.key.eq_ignore_ascii_case("TXXX"));
    match described {
        Some(field) => field.value.to_string(),
        None => raw.key.rsplit(':').next().unwrap_or_default().to_string(),
    }
}

fn is_blank(tag: &Tag) -> bool {
    match (&tag.std, &tag.raw.value) {
        (Some(StandardTag::TrackNumber(0)), _) => true,
        (_, RawValue::String(text)) => text.trim_matches(['\0', ' ']).is_empty(),
        _ => false,
    }
}

/// Retire le remplissage par espaces, et ce qu'un bloc sans contenu ferait croire.
fn clean_id3v1(tags: &mut Vec<Tag>) {
    // En-tête « APETAGEX » dont le « TAG » tombe à 128 octets de la fin.
    if tags.iter().any(|tag| matches!(&tag.std, Some(StandardTag::TrackTitle(title)) if title.as_str() == "EX\u{D0}\u{7}")) {
        tags.clear();
        return;
    }
    for tag in tags.iter_mut() {
        let Some(StandardTag::TrackTitle(text) | StandardTag::Artist(text) | StandardTag::Album(text) | StandardTag::Comment(text)) = &mut tag.std else { continue };
        *text = Arc::new(text.trim_end().to_string());
        tag.raw.value = RawValue::String(text.clone());
    }
    // Bloc entièrement vide : le genre 0 (« Blues ») n'a pas été choisi.
    let only_genre = tags.iter().all(|tag| is_blank(tag) || matches!(tag.std, Some(StandardTag::Genre(_))));
    if only_genre {
        tags.retain(|tag| !matches!(&tag.std, Some(StandardTag::Genre(genre)) if genre.as_str() == "Blues"));
    }
}
