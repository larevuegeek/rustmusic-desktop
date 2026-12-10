use crate::models::shared::ListWindow;
use crate::models::genres::GenreFilters;

pub struct GenresPage {
    pub library_id: i64,
    pub sort: String,
    pub search: String,
    /// Genres cochés dans la liste de recherche : la grille ne montre qu'eux.
    pub picked: Vec<String>,
    /// Ligne de la liste choisie au clavier.
    pub cursor: Option<usize>,
    pub filters: GenreFilters,
    pub without_genre: bool,
    /// Les éléments bâtis de la liste filtrée.
    pub window: ListWindow,
}
