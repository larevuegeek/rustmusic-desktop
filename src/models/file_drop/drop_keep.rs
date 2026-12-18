/// Ce que « Ajouter à la bibliothèque » y met : dossiers suivis et fichiers seuls.
#[derive(Debug, Clone, PartialEq)]
pub struct DropKeep {
    pub library: i64,
    pub folders: Vec<String>,
    /// Fichiers déposés que la bibliothèque n'a pas.
    pub files: Vec<String>,
}
