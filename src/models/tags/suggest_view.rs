/// Propositions sous la case en cours d'édition de l'atelier, tirées du chemin.
pub struct SuggestView {
    pub groups: Vec<SuggestGroup>,
    /// « Remplir toute la colonne Titre de la même façon (12 morceaux) ».
    pub fill: Option<String>,
}

/// Un groupe : « Du nom du fichier », « Du dossier », « Du dossier parent ».
pub struct SuggestGroup {
    pub label: String,
    pub items: Vec<SuggestItem>,
}

pub struct SuggestItem {
    pub msg: crate::models::app::Msg,
    pub value: String,
    /// Le nom (fichier ou dossier) d'où vient la valeur.
    pub from: String,
    pub on: bool,
}
