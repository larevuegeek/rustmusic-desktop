use crate::models::app::{Choice, Field, Msg};

/// La barre d'outils d'une liste ou d'une fiche, sur une ligne. Chaque page ne remplit
/// que les contrôles qu'elle active ; l'ordre est celui du gabarit commun.
#[derive(Debug, Clone, Default)]
pub struct Toolbar {
    /// À gauche : la recherche de la liste.
    pub search: Option<ToolbarSearch>,
    /// Ce qu'on voit (Morceaux, Albums, Artistes), sur les fiches qui l'ont.
    pub shows: Vec<ShowOption>,
    /// À droite : le tri.
    pub sort: Option<ToolbarSort>,
    /// Boutons propres à la page, avant l'affichage.
    pub actions: Vec<ToolbarAction>,
    /// Grille ou liste.
    pub views: Vec<Choice>,
    /// Le bouton Colonnes de la vue tableau.
    pub columns: Option<Msg>,
    /// Densité à trois niveaux : cartes en grille, lignes en liste.
    pub density: Vec<Choice>,
    /// « Sélectionner », toujours en dernier, et son état.
    pub select: Option<bool>,
}

#[derive(Debug, Clone)]
pub struct ToolbarSearch {
    pub value: String,
    pub placeholder: String,
    pub clear: String,
    pub field: Field,
}

/// Une option du choix Morceaux / Albums / Artistes, avec son nombre.
#[derive(Debug, Clone)]
pub struct ShowOption {
    pub label: String,
    pub icon: String,
    pub count: String,
    pub active: bool,
    pub msg: Msg,
}

#[derive(Debug, Clone)]
pub struct ToolbarSort {
    pub anchor: &'static str,
    pub open: bool,
    pub label: String,
    pub icon: String,
    pub options: Vec<Choice>,
    /// Flèche du sens, quand le tri en a un.
    pub arrow: Option<&'static str>,
    /// « Inverser l'ordre » en bas du menu.
    pub reverse: Option<Msg>,
}

#[derive(Debug, Clone)]
pub struct ToolbarAction {
    pub icon: String,
    pub label: String,
    pub title: String,
    pub pressed: bool,
    pub msg: Msg,
}
