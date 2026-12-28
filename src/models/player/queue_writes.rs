use std::collections::BTreeMap;
use std::sync::atomic::AtomicUsize;
use std::sync::Arc;

/// Les changements de la file à l'écran, et leur écriture en base.
#[derive(Default)]
pub struct QueueWrites {
    /// Profil de la file changée en dernier.
    pub profile: i64,
    pub turn: u64,
    /// Écritures demandées et pas finies.
    pub pending: Arc<AtomicUsize>,
    /// Dernier changement écrit, par profil.
    pub written: Arc<tokio::sync::Mutex<BTreeMap<i64, u64>>>,
}

/// L'état des écritures au moment de relire la base.
#[derive(Debug, Clone, Copy)]
pub struct QueueMark {
    pub turn: u64,
    pub pending: bool,
}
