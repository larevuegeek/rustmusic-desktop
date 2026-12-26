//! Points de boucle écrits dans les tags (musique de jeu) : `LOOPSTART` avec `LOOPLENGTH` ou
//! `LOOPEND`, comptés en échantillons du fichier.

use std::path::Path;
use std::time::Duration;

use karbon_audio::metadata::{read_metadata, read_metadata_from, AudioMetadata};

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
    let read = || {
        if !stream::is_remote(path) {
            return read_metadata(path).ok();
        }
        // Lu une fois reçu en entier, sans gêner le téléchargement.
        stream::complete(path, REMOTE_WAIT).filter(|&received| received)?;
        read_metadata_from(stream::stream_input(path)?.ok()?.reader).ok()
    };
    // Un fichier abîmé ne doit pas emporter la tâche.
    std::panic::catch_unwind(read).ok().flatten().map(|file| from_metadata(&file)).unwrap_or_default()
}

fn from_metadata(file: &AudioMetadata) -> LoopPoints {
    let items = file.tags.items().iter().filter_map(|item| Some((free_name(item.key.name()), item.values.first()?.as_str())));
    from_pairs(items, f64::from(file.properties.sample_rate))
}

/// `NOM` d'un tag, sans ce qui le précède (`com.apple.iTunes:NOM`).
fn free_name(name: &str) -> &str {
    name.rsplit(':').next().unwrap_or_default()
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
