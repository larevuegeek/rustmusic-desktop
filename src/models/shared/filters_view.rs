use crate::models::app::Msg;
use crate::models::shared::{FilterOption, FilterToggle};

/// Un panneau Filtres et les pastilles des filtres actifs.
pub struct FiltersView {
    /// Identifiant du bouton, ancre du panneau (« albums.filters »).
    pub anchor: &'static str,
    /// « 12 albums sur 602 », « Voir 12 albums ».
    pub live: String,
    pub show: String,
    pub badge: usize,
    pub pills: Vec<FilterOption>,
    pub toggles: Vec<FilterToggle>,
    /// Rubriques tirées des albums (pas pour les compositeurs).
    pub by_album: bool,
    /// « Tous », « 2 choisis ».
    pub genre_sum: String,
    pub genre_on: bool,
    pub genre_placeholder: String,
    /// Texte du champ replié : « Choisir parmi 89 genres », ou les genres choisis.
    pub genre_field: String,
    pub genre_open: bool,
    pub genre_query: String,
    pub genre_msg: Msg,
    /// Rubrique Genres affichée (pas sur la fiche d'un genre).
    pub genre_shown: bool,
    /// « Sans genre », sous la liste des genres.
    pub untagged: Option<FilterToggle>,
    /// Liste des années : résumé, champ replié, dépliée ou non, et ses choix.
    pub year_sum: String,
    pub year_on: bool,
    pub year_field: String,
    pub year_open: bool,
    pub year_msg: Msg,
    pub years: Vec<FilterOption>,
    pub reset_msg: Msg,
    /// Genres cochés d'abord, puis les plus fournis.
    pub genres: Vec<FilterOption>,
    /// Aucun genre ne contient le texte cherché.
    pub genre_empty: String,
    pub decades: Vec<FilterOption>,
    pub types: Vec<FilterOption>,
    pub tiers: Vec<FilterOption>,
    pub formats: Vec<FilterOption>,
}
