use crate::models::albums::*;

/// La fenêtre « Séparer l'album » telle qu'affichée.
pub struct SplitView {
    pub title: String,
    pub subtitle: String,
    pub manual: bool,
    pub note: SplitNote,
    pub groups: Vec<SplitGroup>,
    /// « 3 titres choisis » ; `None` : rien de coché.
    pub selected: Option<String>,
    pub confirm: String,
    /// Au moins deux albums.
    pub ready: bool,
    pub applying: bool,
}
