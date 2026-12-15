//! Chemin d'une piste virtuelle : `<fichier audio>#cue/<numéro de piste>`.

use std::path::{Path, PathBuf};

pub const MARKER: &str = "#cue/";

pub fn build(audio: &str, number: u32) -> String {
    format!("{audio}{MARKER}{number}")
}

/// (fichier audio, numéro) ; seul le suffixe exact `#cue/<chiffres>` compte.
pub fn parse(path: &str) -> Option<(&str, u32)> {
    let (audio, digits) = path.rsplit_once(MARKER)?;
    if audio.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    Some((audio, digits.parse().ok()?))
}

pub fn is_virtual(path: &str) -> bool {
    parse(path).is_some()
}

pub fn is_virtual_path(path: &Path) -> bool {
    path.to_str().is_some_and(is_virtual)
}

/// Le fichier du disque. Lecture seule : jamais pour écrire, renommer, déplacer ou supprimer.
pub fn real_path(path: &str) -> &str {
    parse(path).map_or(path, |(audio, _)| audio)
}

/// [`real_path`] pour un `Path` ; un chemin ordinaire revient tel quel.
pub fn real_file(path: &Path) -> PathBuf {
    path.to_str().and_then(parse).map_or_else(|| path.to_path_buf(), |(audio, _)| PathBuf::from(audio))
}
