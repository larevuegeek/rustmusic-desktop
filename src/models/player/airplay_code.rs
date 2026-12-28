use std::sync::Arc;

use crate::core::network_player::airplay::pairing::PairingTicket;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AirplayCodeStep {
    /// L'appareil est prié d'afficher un code.
    Asking,
    /// Le code s'affiche : saisie.
    Ready,
    Checking,
    /// Plus de code en cours : en demander un autre.
    Failed,
}

/// Fenêtre « Un code s'affiche sur … ». Fermée, son ticket est rendu et l'association s'arrête.
#[derive(Clone)]
pub struct AirplayCode {
    pub id: String,
    pub name: String,
    /// L'appareil s'utilise aussi en AirPlay 1.
    pub airplay1: bool,
    pub code: String,
    pub step: AirplayCodeStep,
    /// Message déjà traduit.
    pub error: Option<String>,
    pub ticket: Arc<PairingTicket>,
}

/// Le code n'est jamais écrit.
impl std::fmt::Debug for AirplayCode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AirplayCode").field("id", &self.id).field("step", &self.step).finish_non_exhaustive()
    }
}
