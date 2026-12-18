use crate::models::albums::*;

/// Les lignes d'une section en grille, celles qui entourent la vue.
pub struct RowGrid {
    pub section: usize,
    /// Lignes en tout, et rang de la case de la première bâtie.
    pub count: usize,
    pub start: usize,
    pub cols: usize,
    /// Case par case ; les morceaux se lisent de haut en bas, colonne après colonne.
    pub rows: Vec<AlbumTrack>,
}
