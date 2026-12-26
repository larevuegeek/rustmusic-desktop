//! Points de boucle écrits dans les tags (musique de jeu) : `LOOPSTART` avec `LOOPLENGTH` ou
//! `LOOPEND`, comptés en échantillons du fichier.

use std::path::Path;
use std::time::Duration;

use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::TrackType;
use symphonia::core::io::{MediaSource, MediaSourceStream};
use symphonia::core::meta::{MetadataRevision, RawTag};

use crate::core::audio_metadata::extractor::extractor;
use crate::core::audio_metadata::tag_format::revisions::file_tags;
use crate::core::cue::virtual_path;
use crate::core::subsonic::stream;
use crate::models::player::LoopPoints;

/// Attente d'un morceau distant encore en téléchargement.
const REMOTE_WAIT: Duration = Duration::from_secs(60);

/// Points des tags de `path`, en secondes ; vides s'il n'en porte pas ou reste injoignable.
/// Bloquant : à appeler hors du fil de l'interface.
pub fn read(path: &Path) -> LoopPoints {
    // Une piste CUE n'a pas de tags à elle : ceux du fichier valent pour tout l'album.
    if virtual_path::is_virtual_path(path) {
        return LoopPoints::default();
    }
    if stream::is_remote(path) {
        // Lu une fois reçu en entier, sans gêner le téléchargement.
        if stream::complete(path, REMOTE_WAIT) != Some(true) {
            return LoopPoints::default();
        }
        let Some(Ok((source, ext))) = stream::open(path) else { return LoopPoints::default() };
        return read_source(source, ext.as_deref()).unwrap_or_default();
    }
    let ext = path.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase);
    if matches!(ext.as_deref(), Some("dsf" | "dff")) {
        let read = || extractor::extract(path).ok().map(|file| from_pairs(file.tags.custom_tags.iter().map(|(k, v)| (k.as_str(), v.as_str())), f64::from(file.sample_rate)));
        return std::panic::catch_unwind(read).ok().flatten().unwrap_or_default();
    }
    let Ok(file) = std::fs::File::open(path) else { return LoopPoints::default() };
    read_source(Box::new(file), ext.as_deref()).unwrap_or_default()
}

fn read_source(source: Box<dyn MediaSource>, ext: Option<&str>) -> Option<LoopPoints> {
    let mut hint = Hint::new();
    if let Some(ext) = ext {
        hint.with_extension(ext);
    }
    let mss = MediaSourceStream::new(source, Default::default());
    let mut format = symphonia::default::get_probe().probe(&hint, mss, Default::default(), Default::default()).ok()?;
    let rate = format.default_track(TrackType::Audio)?.codec_params.as_ref()?.audio()?.sample_rate?;
    let mut metadata = format.metadata();
    Some(from_revision(&*file_tags(&mut metadata)?, f64::from(rate)))
}

fn from_revision(tags: &MetadataRevision, rate: f64) -> LoopPoints {
    let all = tags.media.tags.iter().chain(tags.per_track.iter().flat_map(|t| t.metadata.tags.iter()));
    let pairs: Vec<(String, String)> = all.map(|tag| (free_name(&tag.raw), tag.raw.value.to_string())).collect();
    from_pairs(pairs.iter().map(|(k, v)| (k.as_str(), v.as_str())), rate)
}

/// `NOM` d'un tag : `NOM` (Vorbis, APE), `TXXX` et sa description (ID3), `…iTunes:NOM` (MP4).
fn free_name(raw: &RawTag) -> String {
    match raw.sub_fields.iter().flatten().next().filter(|_| raw.key.eq_ignore_ascii_case("TXXX")) {
        Some(field) => field.value.to_string(),
        None => raw.key.rsplit(':').next().unwrap_or_default().to_string(),
    }
}

/// Sans casse, `_`, `-` ni espace : `Loop_Start`, `LOOP START`.
fn plain(name: &str) -> String {
    name.chars().filter(|c| !matches!(c, '_' | '-' | ' ')).map(|c| c.to_ascii_uppercase()).collect()
}

/// Les points des paires clé/valeur ; `LOOPLENGTH` prime sur `LOOPEND`. Un début ou une fin qui
/// n'a pas de sens annule tout.
fn from_pairs<'a>(pairs: impl Iterator<Item = (&'a str, &'a str)>, rate: f64) -> LoopPoints {
    let (mut start, mut length, mut end) = (None, None, None);
    for (name, value) in pairs {
        let slot = match plain(name).as_str() {
            "LOOPSTART" => &mut start,
            "LOOPLENGTH" => &mut length,
            "LOOPEND" => &mut end,
            _ => continue,
        };
        if slot.is_none() {
            *slot = Some(value.trim_matches(['\0', ' ']).parse::<u64>().ok());
        }
    }
    let from = start.flatten().unwrap_or(0);
    let end = match (length, end) {
        (None, None) => Some(None),
        (Some(Some(length)), _) => from.checked_add(length).map(Some),
        (_, end) => end.flatten().map(Some),
    };
    match end {
        Some(end) if rate > 0. && start != Some(None) && end.is_none_or(|end| end > from) => {
            LoopPoints { start: start.flatten().map(|n| n as f64 / rate), end: end.map(|n| n as f64 / rate) }
        }
        _ => LoopPoints::default(),
    }
}

#[cfg(test)]
mod tests;
