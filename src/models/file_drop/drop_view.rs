use crate::models::file_drop::{DropRefusal, DropZones};

/// L'écran de dépôt.
#[derive(Debug, Clone, PartialEq)]
pub enum DropView {
    Zones(DropZones),
    Refused(DropRefusal),
}
