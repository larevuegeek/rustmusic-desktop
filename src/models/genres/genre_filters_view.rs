use karbon_ui::ui::prelude::*;
use crate::models::app::Msg;
use crate::models::shared::FilterOption;

/// Le panneau Filtres et les pastilles des filtres actifs.
pub struct GenreFiltersView {
    /// « 4 genres sur 91 », « Voir 4 genres ».
    pub live: String,
    pub show: String,
    /// Filtres actifs du panneau.
    pub badge: usize,
    /// Curseur « Masquer les petits genres » : cran, dernier cran, remplissage (0 à 1).
    pub min_step: f64,
    pub min_last: f64,
    pub min_fill: f32,
    /// « Garde 50 titres et plus », ou « Aucun ».
    pub min_label: String,
    pub min_on: bool,
    /// Un repère par cran, allumé jusqu'au cran choisi.
    pub min_ticks: Vec<bool>,
    /// « 34 » « genres gardés », « 57 » « masqués » (vide sans masqué), puis les premiers masqués.
    pub min_kept: (String, String),
    pub min_hidden: (String, String),
    pub min_names: String,
    pub decades: Vec<FilterOption>,
    pub tiers: Vec<FilterOption>,
    pub formats: Vec<FilterOption>,
    /// Albums sans genre : texte de l'interrupteur, état.
    pub untagged: Option<String>,
    pub untagged_on: bool,
    pub pills: Vec<FilterOption>,
    /// Avec décennies, niveaux ou formats : les titres et albums qui les passent.
    pub kept: String,
}

/// Une ligne de la liste de recherche.
#[derive(Clone)]
pub struct GenreHit {
    pub name: String,
    /// Le nom coupé autour du texte cherché.
    pub before: String,
    pub hit: String,
    pub after: String,
    pub covers: [Option<String>; 4],
    pub tiles: [Vec<Background>; 4],
    pub summary: String,
    pub on: bool,
    /// Ligne choisie au clavier.
    pub active: bool,
    pub msg: Msg,
}

/// La liste de recherche et les genres choisis.
pub struct GenreSearchView {
    pub head: String,
    pub picked: String,
    pub hits: Vec<GenreHit>,
    /// Pastilles dans le champ (deux au plus, sinon une seule « 3 genres »).
    pub picks: Vec<FilterOption>,
}
