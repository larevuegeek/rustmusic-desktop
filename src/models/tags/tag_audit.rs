use crate::commands::library::audit_command::AuditReport;

/// L'inventaire « À corriger » de l'atelier vide.
#[derive(Default)]
pub struct TagAudit {
    pub library_id: Option<i64>,
    pub loading: bool,
    pub error: Option<String>,
    pub report: Option<AuditReport>,
    /// Fichiers distincts concernés : un même fichier compte dans plusieurs catégories.
    pub concerned: usize,
    pub seq: u64,
}
