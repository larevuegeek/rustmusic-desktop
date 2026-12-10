use std::collections::HashMap;
use crate::models::shared::{ListFilters, ListWindow};
use crate::service::library::composer::ComposerView;

pub struct ArtistsPage {
    pub library_id: i64,
    pub sort: String,
    pub search: String,
    pub search_term: String,
    pub(crate) search_gen: u64,
    pub filters: ListFilters,
    /// Les albums où figure chaque artiste (id → ids d'albums), pour le panneau.
    pub album_links: HashMap<String, Vec<String>>,
    /// Les éléments bâtis de la liste filtrée.
    pub window: ListWindow,
    pub composers: Vec<ComposerView>,
}
