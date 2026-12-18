use crate::models::shared::Toolbar;
use crate::models::tracks::Table;

/// Ce que la barre d'outils et la liste lisent.
pub struct TracksView {
    pub table: Table,
    pub bar: Toolbar,
    pub loaded: String,
    pub letters: Vec<(&'static str, bool)>,
}
