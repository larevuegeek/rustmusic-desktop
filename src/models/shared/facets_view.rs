use crate::models::app::Msg;

/// Les menus de filtres d'une page, dans l'ordre Genre, Année, Qualité.
#[derive(Clone, Default)]
pub struct FacetsView {
    pub menus: Vec<FacetMenu>,
}

/// Une pastille de filtre et son menu.
#[derive(Clone)]
pub struct FacetMenu {
    pub anchor: &'static str,
    pub icon: &'static str,
    pub title: String,
    /// Le choix en cours, sinon le nom du filtre.
    pub label: String,
    pub active: bool,
    pub open: bool,
    pub toggle: Msg,
    pub options: Vec<FacetOption>,
}

/// Un choix du menu : « Tous », un genre, une décennie et ses années, un niveau et ses groupes.
#[derive(Clone)]
pub struct FacetOption {
    pub label: String,
    pub count: String,
    pub active: bool,
    pub msg: Msg,
    /// Rangé sous le choix qui le précède (une année sous sa décennie).
    pub nested: bool,
}
