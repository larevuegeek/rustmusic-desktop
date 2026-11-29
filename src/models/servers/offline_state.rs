use std::collections::{HashMap, HashSet};

/// Morceaux hors ligne d'un serveur.
#[derive(Debug, Clone, Default)]
pub struct OfflineCount {
    pub ready: usize,
    pub pending: usize,
    pub bytes: u64,
}

/// Les morceaux de serveur gardés hors ligne.
#[derive(Debug, Clone, Default)]
pub struct OfflineState {
    /// Téléchargés : jouables serveur éteint.
    pub ready: HashSet<String>,
    /// En attente de téléchargement.
    pub pending: HashSet<String>,
    pub by_server: HashMap<i64, OfflineCount>,
}
