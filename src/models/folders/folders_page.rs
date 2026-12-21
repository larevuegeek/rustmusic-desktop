use crate::entity::library::dir_entry::DirEntry;
use crate::models::shared::ListWindow;

#[derive(Default)]
pub struct FoldersPage {
    pub library_id: i64,
    pub path: Option<String>,
    pub breadcrumb: Vec<(String, String)>,
    pub entries: Vec<DirEntry>,
    pub loading: bool,
    pub search: String,
    pub sort: &'static str,
    pub without_covers: bool,
    /// Les éléments bâtis du dossier ouvert.
    /// Dossiers en grille (tout, en liste).
    pub window: ListWindow,
    /// Fichiers en grille.
    pub files_window: ListWindow,
    /// Bibliothèque d'un serveur : ses dossiers viennent de l'arbre virtuel, pas du disque.
    pub is_remote: bool,
    pub remote: Option<std::sync::Arc<crate::service::library::remote_folders::RemoteTree>>,
}
