use crate::models::home::*;

/// Une carte du panneau « Ensuite » (`Card`).
#[derive(Debug, Clone)]
pub struct Card {
    pub key: String,
    pub title: String,
    pub artist_name: String,
    pub duration: f64,
    /// « 03:42 ».
    pub duration_label: String,
    pub cover_path: Option<String>,
    pub launch: Launch,
}

/// Un groupe du panneau : la file, les derniers écoutés ou du hasard, chacun sous son titre.
#[derive(Debug, Clone)]
pub struct CardGroup {
    pub key: &'static str,
    /// « Ensuite », « Récemment joués »…
    pub label: String,
    /// Rang de sa première carte dans le panneau : le plafond vaut pour tous les groupes.
    pub start: usize,
    pub cards: Vec<Card>,
}
