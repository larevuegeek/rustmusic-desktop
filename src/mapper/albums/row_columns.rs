//! Colonnes des listes de titres des pages de détail : deux, trois en très grand écran (#25).

use crate::app::music_app::MusicApp;
use crate::models::albums::{AlbumTrack, RowGrid};
use crate::models::shared::SectionWindows;

/// Largeur de contenu dès laquelle les listes passent à trois colonnes ; la page
/// morceau range ses cartes sur trois colonnes au même seuil (`@min-[1700px]`).
pub(crate) const WIDE_CONTENT: f32 = 1700.;

/// En dessous, les lignes tiennent sur une colonne (`@max-[900px]`).
const NARROW_CONTENT: f32 = 900.;

impl MusicApp {
    /// Largeur de la fenêtre moins la barre latérale.
    pub(crate) fn main_width(&self) -> f32 {
        let (width, _) = self.viewport.get();
        let sidebar = if self.route().is_full_page() || self.sidebar_gone() {
            0.
        } else if self.sidebar_collapsed {
            77.
        } else {
            289.
        };
        width - sidebar
    }

    /// Largeur du contenu d'une page de détail, marges retirées.
    pub(crate) fn content_width(&self) -> f32 {
        let width = self.main_width();
        width - if width >= 768. { 64. } else { 32. }
    }

    /// Colonnes des listes de titres : trois si le contenu d'une page de détail est très large.
    pub(crate) fn row_columns(&self) -> usize {
        if self.content_width() >= WIDE_CONTENT { 3 } else { 2 }
    }

    /// Les lignes d'une section en grille qui entourent la vue ; `before` : lignes des
    /// sections précédentes, `line(i)` : la ligne du morceau `i` de la section.
    pub(crate) fn row_grid(&self, windows: &SectionWindows, section: usize, before: usize, count: usize, line: impl Fn(usize) -> AlbumTrack) -> RowGrid {
        let cols = if self.content_width() < NARROW_CONTENT { 1 } else { self.row_columns() };
        let range = windows.range(section, before, count, cols);
        RowGrid { section, count, start: range.start, cols, rows: range.map(|cell| line(cell_index(cell, count, cols))).collect() }
    }
}

/// Le morceau d'une case (comptée rangée par rangée) quand `len` morceaux se lisent en
/// `n` colonnes de haut en bas : la même place que `split_columns`.
pub(crate) fn cell_index(cell: usize, len: usize, n: usize) -> usize {
    let (row, column) = (cell / n, cell % n);
    column * (len / n) + column.min(len % n) + row
}

/// Des albums dépassent-ils de leur carrousel ? Mêmes largeurs de carte qu'`AlbumCarousel.ui`.
pub(crate) fn carousel_overflows(count: usize, content: f32) -> bool {
    let card = match content {
        w if w >= 1280. => 200.,
        w if w >= 1152. => 185.,
        w if w >= 1024. => 165.,
        _ => 150.,
    };
    count as f32 * (card + 18.) - 18. > content
}

/// Répartit les lignes en `n` colonnes lues de haut en bas, les premières les plus longues ;
/// toujours `n` colonnes, pour des largeurs égales d'un groupe à l'autre.
pub(crate) fn split_columns<T>(rows: Vec<T>, n: usize) -> Vec<Vec<T>> {
    let n = n.max(1);
    let (base, extra) = (rows.len() / n, rows.len() % n);
    let mut rows = rows.into_iter();
    (0..n).map(|c| rows.by_ref().take(base + usize::from(c < extra)).collect()).collect()
}
