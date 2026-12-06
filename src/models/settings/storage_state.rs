/// Les tâches en cours, pour leurs roues.
#[derive(Default)]
pub struct StorageState {
    pub rescanning: bool,
    pub portraits: bool,
    pub covers: bool,
    pub cleaning: bool,
    pub repairing: bool,
    /// Table des genres en reconstruction après un changement de séparateurs.
    pub genres: bool,
    /// Export automatique des playlists : passe en cours, dernier compte rendu, dernière
    /// erreur montrée, rang de la dernière relance demandée.
    pub exporting: bool,
    pub export_report: Option<crate::service::playlist::auto_export::ExportReport>,
    pub export_error: String,
    pub export_seq: u64,
}
