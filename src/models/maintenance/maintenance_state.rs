/// Écran de mise à jour du démarrage : une question à poser, ou un travail en cours (clé de
/// traduction de son libellé).
pub(crate) enum MaintenanceState {
    GenreQuestion(crate::models::maintenance::GenreQuestion),
    Working(&'static str),
}
