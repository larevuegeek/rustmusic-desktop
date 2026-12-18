use crate::models::tags::*;

pub struct WorkshopView {
    /// La sélection (sinon une catégorie du bilan), et vide.
    pub basket: bool,
    pub empty: bool,
    /// Catégorie : icône et couleur de sa gravité, à la place de la pochette.
    pub category: Option<(&'static str, &'static str)>,
    pub head_cover: Option<String>,
    pub source: String,
    pub artist: Option<String>,
    pub year: Option<String>,
    pub files_label: String,
    pub changes: usize,
    pub changes_label: String,
    pub undo: usize,
    pub pending: usize,
    pub write_label: String,
    pub launching: bool,
    pub panel: bool,
    pub leave: Option<String>,
    pub error: Option<String>,
    pub selected: usize,
    pub total: usize,
    /// Points à vérifier : clé, nombre, action (« online », « fill_album_artist », « clean »).
    pub issues: Vec<(&'static str, usize, &'static str)>,
    pub issue_count: usize,
    /// « 3 points à vérifier ».
    pub issues_label: String,
    /// La portée, coupée autour du nombre sélectionné : « Sur », « titres sur 12 ».
    pub scope_before: String,
    pub scope_after: String,
    pub only_issues: bool,
    pub menu: Option<String>,
    pub columns: Vec<Column>,
    pub all_columns: Vec<(usize, String, bool)>,
    pub rows: Vec<Row>,
    /// Lignes en tout et rang de la première bâtie (grille fenêtrée).
    pub lines_total: usize,
    pub shown_from: usize,
    /// Génération de la zone défilante : un tri ou un filtre repart du haut.
    pub view: u64,
    pub all_selected: bool,
    pub some_selected: bool,
    pub min_width: f32,
    pub editing: bool,
    pub draft: String,
    pub inspector: Option<Inspector>,
    pub notice: Option<(String, bool)>,
}
