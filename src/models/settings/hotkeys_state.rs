use std::collections::HashMap;

/// Raccourcis globaux (Réglages › Raccourcis) : saisie en cours, état de chaque raccourci.
#[derive(Default)]
pub struct HotkeysState {
    /// Action dont la combinaison globale est en saisie.
    pub editing: Option<String>,
    /// État rendu par le système, par action : `active`, `active:<touches>` (choisies par le
    /// bureau sous Wayland), `taken`, `unavailable`.
    pub status: HashMap<String, String>,
    /// Le service n'a pas pu démarrer.
    pub failed: bool,
    /// Combinaison refusée pendant la saisie (sans Ctrl, Alt ni Win).
    pub notice: Option<String>,
}
