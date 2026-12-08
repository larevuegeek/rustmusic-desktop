use crate::models::shared::{Facets, ListWindow};
pub struct AlbumsPage {
    pub library_id: i64,
    pub sort: String,
    pub search: String,
    pub search_term: String,
    pub(crate) search_gen: u64,
    pub compilations: bool,
    pub without_cover: bool,
    /// Genre, année ou décennie, niveau de qualité.
    pub facets: Facets,
    /// Les éléments bâtis de la liste filtrée.
    pub window: ListWindow,
}
