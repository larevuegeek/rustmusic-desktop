use std::time::Instant;

use crate::models::shared::ListWindow;

/// Clé du stockage local : section dépliée.
pub const QUEUE_PAST_KEY: &str = "rustmusic:queue-past";

/// Section « Précédents » de la file (volet et mini-lecteur).
pub struct QueuePast {
    /// Dépliée, retenu d'une fois sur l'autre.
    pub open: bool,
    pub window: ListWindow,
    /// Dernier placement de la vue sur le titre en cours, et le décalage obtenu.
    pub placed: Option<Instant>,
    pub offset: f32,
    /// L'utilisateur a fait défiler la file : elle ne suit plus le titre en cours.
    pub moved: bool,
}
