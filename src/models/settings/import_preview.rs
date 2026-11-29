use crate::service::export::import_service::ImportReport;

/// Ce qu'un import de sauvegarde ferait, montré avant de le faire.
#[derive(Debug, Clone)]
pub struct ImportPreview {
    pub path: String,
    pub report: ImportReport,
    /// Remplacer les playlists du même nom (jamais par défaut).
    pub replace: bool,
    pub busy: bool,
}
