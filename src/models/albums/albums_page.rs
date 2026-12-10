use crate::models::shared::{ListFilters, ListWindow};
pub struct AlbumsPage {
    pub library_id: i64,
    pub sort: String,
    pub search: String,
    pub search_term: String,
    pub(crate) search_gen: u64,
    pub filters: ListFilters,
    /// Les éléments bâtis de la liste filtrée.
    pub window: ListWindow,
}
