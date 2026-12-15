//! Découpage d'un chemin de fichier, Windows ou Unix.

/// Chemin de fichier → (dossier avec séparateur final, nom du fichier) ; celui d'une piste CUE
/// donne son fichier audio.
pub fn split_path(path: &str) -> (String, String) {
    let path = crate::core::cue::virtual_path::real_path(path);
    match path.rfind(['/', '\\']) {
        Some(i) => (path[..=i].to_string(), path[i + 1..].to_string()),
        None => (String::new(), path.to_string()),
    }
}
