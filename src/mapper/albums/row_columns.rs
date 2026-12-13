//! Colonnes des listes de titres des pages de détail : deux, trois en très grand écran (#25).

use crate::app::music_app::MusicApp;

/// Largeur de contenu dès laquelle les listes passent à trois colonnes ; la page
/// morceau range ses cartes sur trois colonnes au même seuil (`@min-[1700px]`).
pub(crate) const WIDE_CONTENT: f32 = 1700.;

impl MusicApp {
    /// Largeur de la fenêtre moins la barre latérale.
    pub(crate) fn main_width(&self) -> f32 {
        let (width, _) = self.viewport.get();
        let sidebar = if self.route().is_full_page() {
            0.
        } else if self.sidebar_collapsed {
            77.
        } else {
            289.
        };
        width - sidebar
    }

    /// Colonnes des listes de titres : trois si le contenu d'une page de détail est très large.
    pub(crate) fn row_columns(&self) -> usize {
        let width = self.main_width();
        let padding = if width >= 768. { 64. } else { 32. };
        if width - padding >= WIDE_CONTENT { 3 } else { 2 }
    }
}

/// Répartit les lignes en `n` colonnes lues de haut en bas, les premières les plus longues ;
/// toujours `n` colonnes, pour des largeurs égales d'un groupe à l'autre.
pub(crate) fn split_columns<T>(rows: Vec<T>, n: usize) -> Vec<Vec<T>> {
    let n = n.max(1);
    let (base, extra) = (rows.len() / n, rows.len() % n);
    let mut rows = rows.into_iter();
    (0..n).map(|c| rows.by_ref().take(base + usize::from(c < extra)).collect()).collect()
}
