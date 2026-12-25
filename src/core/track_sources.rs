//! Ce que le lecteur karbon-audio ne lit pas sur le disque : radio en direct, épisode de podcast
//! en cours de téléchargement, morceau d'un serveur (Subsonic, Jellyfin, RustMusic, DLNA).
//! Le lecteur garde le chemin du bureau ; seule l'ouverture passe par ici.

use std::io;
use std::path::Path;
use std::sync::Arc;

use karbon_audio::decoder::StreamInput;
use karbon_audio::player::SourceProvider;

use crate::core::podcast::download;
use crate::core::radio::live;
use crate::core::subsonic::stream;

/// Le fournisseur à donner au lecteur karbon-audio.
pub fn provider() -> SourceProvider {
    Arc::new(open)
}

/// La source de `path` ; `None` pour un fichier ordinaire, lu depuis le disque.
/// Les pistes CUE n'en ont pas besoin : le lecteur reçoit le fichier et sa plage.
pub fn open(path: &Path) -> Option<io::Result<StreamInput>> {
    // `rustmusic-radio://live` : la radio en cours, ou une erreur si elle est coupée.
    if live::is_live_path(path) {
        return Some(live::stream_input(path).ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "radio stopped")));
    }
    // `remote://…` : le fichier du cache ; sinon un épisode encore en téléchargement.
    stream::stream_input(path).or_else(|| download::stream_input(path))
}

/// Durée annoncée par le podcast ou le serveur d'un fichier encore en route : celle qu'on
/// affiche quand le décodeur ne peut pas la calculer.
pub fn announced_duration(path: &Path) -> Option<f64> {
    let file = stream::cached(path);
    download::get(file.as_deref().unwrap_or(path))?.duration_hint
}

#[cfg(test)]
#[path = "track_sources_tests.rs"]
mod tests;
