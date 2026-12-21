use crate::models::folders::*;
use crate::models::app::Choice;

pub struct FoldersView {
    pub is_root: bool,
    /// Racine d'une bibliothèque distante : rien au-dessus.
    pub at_top: bool,
    pub roots: Vec<RootItem>,
    pub dirs: Vec<EntryItem>,
    pub files: Vec<EntryItem>,
    /// Grille : dossiers en tout (liste : entrées) et rang du premier bâti.
    pub total: usize,
    pub shown_from: usize,
    /// Grille : fichiers en tout et rang du premier bâti.
    pub files_total: usize,
    pub files_from: usize,
    pub crumbs: Vec<Crumb>,
    pub dir_count: Option<String>,
    pub file_count: Option<String>,
    pub has_files: bool,
    pub empty_folder: bool,
    pub no_match: bool,
    pub placeholder: String,
    pub sort_label: String,
    pub sort_icon: &'static str,
    pub sorts: Vec<Choice>,
    pub views: Vec<Choice>,
    pub music_here: bool,
}
