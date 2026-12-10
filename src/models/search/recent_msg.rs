use crate::models::app::Msg;

/// Recherches récentes, sous le champ de recherche vide.
#[derive(Debug, Clone, PartialEq)]
pub enum RecentMsg {
    /// Le champ prend (ou perd) le focus.
    Focus(bool),
    Loaded(Vec<crate::entity::search::recent_search::RecentSearch>),
    /// Ouvrir l'élément (rang affiché).
    Open(usize),
    Remove(usize),
    Clear,
    /// Lien de la ligne (artiste, album, année) : la liste se ferme d'abord.
    Link(Box<Msg>),
}
