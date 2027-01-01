use crate::models::library::*;
use crate::app::music_app::MusicApp;
use crate::core::cue::virtual_path::real_path;
use karbon_ui::intl::t;

impl CollectionMenu {
    pub fn play_all_label(&self) -> String {
        t(match self.source {
            CollectionSource::Album { .. } => "menu.play_all_album",
            CollectionSource::Genre(_) => "menu.play_all_genre",
            CollectionSource::Composer(_) => "menu.play_all_composer",
            CollectionSource::Period(..) | CollectionSource::Artist(_) | CollectionSource::Folder(_) | CollectionSource::Mix(_) | CollectionSource::Albums { .. } => "artist_view.play_all",
            CollectionSource::Playlist(_) => "menu.play_all_playlist",
        })
    }

    pub fn is_album(&self) -> bool {
        matches!(self.source, CollectionSource::Album { .. })
    }

    /// « Lancer un mix » : un album ou un artiste.
    pub fn can_mix(&self) -> bool {
        matches!(self.source, CollectionSource::Album { .. } | CollectionSource::Artist(_))
    }

    /// « Afficher dans l'Explorateur » : un album ou un artiste.
    pub fn can_reveal(&self) -> bool {
        matches!(self.source, CollectionSource::Album { .. } | CollectionSource::Artist(_))
    }
}

/// Libellé d'« Afficher dans le dossier » selon le système (Explorateur, Finder).
pub fn reveal_label() -> String {
    t(if cfg!(target_os = "windows") {
        "menu.reveal_explorer"
    } else if cfg!(target_os = "macos") {
        "menu.reveal_finder"
    } else {
        "menu.reveal_files"
    })
}

/// Ce que sélectionne « Afficher dans le dossier » pour ces morceaux : leur dossier commun
/// (celui d'un artiste), ou le premier morceau s'ils sont dans un seul dossier ou si ce
/// dossier commun est une racine de bibliothèque.
pub(crate) fn reveal_target(paths: &[&str], roots: &[&str]) -> Option<String> {
    use std::path::Path;
    let paths: Vec<&str> = paths.iter().map(|p| real_path(p)).collect();
    let first = *paths.first()?;
    let mut common = Path::new(first).parent()?.to_path_buf();
    for p in &paths[1..] {
        while !Path::new(p).starts_with(&common) {
            if !common.pop() {
                return Some(first.to_string());
            }
        }
    }
    let single = paths.iter().all(|p| Path::new(p).parent() == Some(common.as_path()));
    let root = roots.iter().any(|r| Path::new(r).starts_with(&common));
    Some(if single || root { first.to_string() } else { common.to_string_lossy().into_owned() })
}

impl MusicApp {
    /// Les playlists qui acceptent les morceaux de la bibliothèque.
    pub fn collection_menu_playlists(&self) -> Vec<&crate::entity::playlist::playlist::Playlist> {
        let server = self.data.libraries.iter().find(|l| Some(l.id) == self.data.library_id).and_then(|l| l.server_id);
        self.data.playlists.iter().filter(|p| !p.is_smart && p.server_id == server).collect()
    }
}
