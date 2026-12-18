//! Les plages bâties des pages de morceaux (playlist, album, artiste) : sans elles, une
//! longue liste dépasse la taille d'arbre admise par karbon-ui et l'application s'arrête.

use std::ops::Range;
use crate::app::music_app::MusicApp;
use crate::controller::shared::list_window::CARDS;
use crate::models::albums::ViewMode;
use crate::models::app::Route;
use crate::models::shared::{ListWindow, SectionWindows};

#[cfg(test)]
pub(crate) mod tests;

/// Lignes gardées en tout : les sections quittées depuis longtemps sont rendues. Une
/// ligne de table pèse trois à quatre fois une ligne de grille.
const KEPT_TABLE: usize = 240;
const KEPT_GRID: usize = 600;

impl SectionWindows {
    /// Les lignes à bâtir d'une section de `len` lignes, `before` lignes la précédant.
    /// Sans demande de sa grille : le haut de la page, puis une rangée par section.
    pub(crate) fn range(&self, section: usize, before: usize, len: usize, cols: usize) -> Range<usize> {
        match self.windows.get(&section) {
            Some(window) => window.range(len),
            None => 0..(CARDS.saturating_sub(before).div_ceil(cols).max(1) * cols).min(len),
        }
    }

    /// La plage demandée par la grille d'une section ; `true` si la vue change.
    pub(crate) fn requested(&mut self, section: usize, range: Range<usize>, at_once: bool, kept: usize) -> bool {
        let window = self.windows.entry(section).or_insert_with(|| ListWindow::new(0));
        if !window.requested(range, at_once) {
            return false;
        }
        self.recent.retain(|s| *s != section);
        self.recent.insert(0, section);
        let windows = &self.windows;
        let mut built = 0;
        self.recent.retain(|s| {
            built += windows.get(s).map_or(0, |w| w.end.max(w.target_end) - w.start);
            *s == section || built <= kept
        });
        let recent = &self.recent;
        self.windows.retain(|s, _| recent.contains(s));
        true
    }
}

impl MusicApp {
    /// La grille d'une section de la page ouverte demande ses lignes.
    pub(crate) fn rows_requested(&mut self, section: usize, range: Range<usize>) -> bool {
        let export = self.export;
        let kept = if self.views.view_mode == ViewMode::Grid { KEPT_GRID } else { KEPT_TABLE };
        let route = self.route().clone();
        let v = &mut self.views;
        let windows = match route {
            Route::Album(_) => v.album.as_mut().map(|p| &mut p.windows),
            Route::Artist(_) => v.artist.as_mut().map(|p| &mut p.windows),
            Route::Playlist(_) | Route::Liked | Route::Recent => v.playlist.as_mut().map(|p| &mut p.windows),
            Route::Genre(_) | Route::Decade(_) | Route::Composer(_) | Route::Mix(_) | Route::Quality(_) => {
                return v.genre.as_mut().is_some_and(|p| p.window.requested(range, export));
            }
            _ => None,
        };
        windows.is_some_and(|w| w.requested(section, range, export, kept))
    }
}
