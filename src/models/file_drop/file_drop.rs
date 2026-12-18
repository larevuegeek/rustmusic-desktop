use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

use crate::models::file_drop::DropSide;
use crate::service::file_drop::drop_preview::DropPreview;

/// Les fichiers qui survolent la fenêtre.
pub struct FileDrop {
    pub paths: Arc<[PathBuf]>,
    pub side: DropSide,
    /// Absent tant que les fichiers se lisent : l'écran montre le nom du dossier.
    pub preview: Option<DropPreview>,
    /// Arrête la lecture quand les fichiers repartent.
    pub cancelled: Arc<AtomicBool>,
}
