use std::path::PathBuf;
use std::sync::Arc;

use crate::models::file_drop::{DropKeep, DropSide};

/// Des fichiers tirés depuis l'Explorateur.
#[derive(Debug, Clone, PartialEq)]
pub enum FileDropMsg {
    Over(Arc<[PathBuf]>, DropSide),
    /// Sortis de la fenêtre, ou Échap.
    Leave,
    Drop(Arc<[PathBuf]>, DropSide),
    /// « Ajouter à la bibliothèque », dans l'avis qui suit un dépôt.
    Keep(Box<DropKeep>),
}
