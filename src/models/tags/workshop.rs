use crate::models::tags::*;
use std::collections::HashSet;

/// L'atelier : la sélection et la catégorie ouverte, chacune avec ses modifications.
/// La page affichée vit dans `views.tags` ; l'autre attend ici.
#[derive(Default)]
pub struct Workshop {
    pub lot: WorkshopLot,
    pub basket: Option<WorkshopPage>,
    pub category: Option<WorkshopPage>,
    pub pending: Option<WorkshopPending>,
    pub search: WorkshopSearch,
    /// Ajouts à la sélection en cours de lecture.
    pub adding: usize,
    pub next_id: u64,
    /// Banc d'essai : la fenêtre d'une pastille du volet replié, ouverte sans survol.
    pub flyout: Option<String>,
}

/// La recherche de la sélection : albums, artistes et morceaux à ajouter.
#[derive(Default)]
pub struct WorkshopSearch {
    pub open: bool,
    pub query: String,
    pub hits: Vec<crate::entity::search::search_result::SearchResult>,
    pub seq: u64,
    pub focus: u32,
    pub pick: Option<usize>,
    /// Déjà ajoutés (`type:id`) : leur bouton le dit.
    pub added: HashSet<String>,
}
