//! La plage bâtie des longues listes : la grille fenêtrée de karbon-ui
//! (`<k-virtual-grid>`) demande les éléments qui entourent la vue, la fenêtre les bâtit
//! (le bas par pas) et saute à un élément (lettre).

use std::ops::Range;
use crate::app::music_app::MusicApp;
use crate::models::shared::ListWindow;

/// Éléments ajoutés par image quand la fenêtre grandit : une plage entière d'un coup
/// dépasse le temps d'une image.
pub(crate) const STEP: usize = 12;

/// Croissance bâtie d'un coup : celle d'un défilement (quelques rangées). Par pas, le
/// bas prendrait du retard sur la vue et laisserait des trous.
pub(crate) const AT_ONCE: usize = 4 * STEP;

/// Éléments gardés au-dessus de l'élément visé (une rangée ou deux de grille).
pub(crate) const CONTEXT: usize = 12;

/// Cartes bâties à l'ouverture d'une grille, avant sa première demande.
pub(crate) const CARDS: usize = 96;

impl Default for ListWindow {
    fn default() -> Self {
        Self::new(CARDS)
    }
}

impl ListWindow {
    pub(crate) fn new(initial: usize) -> Self {
        Self { initial, start: 0, end: initial, target_end: 0, view: 0, target: None }
    }

    /// Une nouvelle zone qui repart du haut (filtres, tri, autre liste).
    pub(crate) fn reset(&mut self) {
        self.start = 0;
        self.end = self.initial;
        self.target_end = 0;
        self.target = None;
        self.view += 1;
    }

    /// Une nouvelle zone placée à la fin d'une liste de `len` éléments.
    pub(crate) fn tail(&mut self, len: usize) {
        self.reset();
        self.start = len.saturating_sub(self.initial / 2);
        self.end = len;
    }

    /// La fenêtre est en train de grandir (`Application::has_frame_work`).
    pub(crate) fn growing(&self) -> bool {
        self.end < self.target_end
    }

    /// Agrandit la fenêtre d'au plus `step` éléments vers `target_end` ; `true` si la vue
    /// change.
    pub(crate) fn advance(&mut self, step: usize) -> bool {
        if self.end >= self.target_end {
            return false;
        }
        self.end = (self.end + step).min(self.target_end);
        if self.end == self.target_end {
            self.target_end = 0;
        }
        true
    }

    /// La plage demandée par la grille (`onrange`) : le haut tout de suite, le bas d'un
    /// coup s'il grandit de peu (défilement), sinon par pas (d'un coup aussi avec
    /// `at_once`, ou pour une plage sans lien avec celle bâtie). `true` si la vue change.
    pub(crate) fn requested(&mut self, range: Range<usize>, at_once: bool) -> bool {
        let goal = if self.growing() { self.target_end } else { self.end };
        if range.start == self.start && range.end == goal {
            return false;
        }
        if at_once || range.start >= self.end || range.end <= self.start || range.end <= self.end + AT_ONCE {
            (self.start, self.end, self.target_end) = (range.start, range.end, 0);
            return true;
        }
        self.start = range.start;
        if range.end <= self.end {
            (self.end, self.target_end) = (range.end, 0);
        } else {
            self.target_end = range.end;
            self.advance(STEP);
        }
        true
    }

    /// Une nouvelle zone qui commence un peu avant `index` et l'amène en haut.
    pub(crate) fn jump(&mut self, index: usize) {
        self.start = index.saturating_sub(CONTEXT);
        self.end = self.start + self.initial;
        self.target_end = 0;
        self.target = Some(index);
        self.view += 1;
    }

    /// Les éléments à bâtir d'une liste de `len` éléments. Une liste devenue plus courte
    /// que le haut de la fenêtre montre sa fin.
    pub(crate) fn range(&self, len: usize) -> Range<usize> {
        if self.start >= len {
            return len.saturating_sub(self.initial)..len;
        }
        self.start..self.end.clamp(self.start, len)
    }

    /// Rang de l'élément visé dans la fenêtre.
    pub(crate) fn target_slot(&self) -> Option<usize> {
        self.target.and_then(|i| i.checked_sub(self.start))
    }
}

impl MusicApp {
    /// Les fenêtres des listes ouvertes : une page de plus, une ligne de plus.
    fn list_windows(&self) -> impl Iterator<Item = &ListWindow> {
        let v = &self.views;
        [
            v.albums.as_ref().map(|p| &p.window),
            v.artists.as_ref().map(|p| &p.window),
            v.genres.as_ref().map(|p| &p.window),
            v.genre.as_ref().map(|p| &p.window),
            v.folders.as_ref().map(|p| &p.window),
            v.folders.as_ref().map(|p| &p.files_window),
            v.show.as_ref().map(|p| &p.window),
            v.tags.as_ref().map(|p| &p.window),
            Some(&v.queue_window),
            Some(&v.queue_past.window),
        ]
        .into_iter()
        .flatten()
        .chain(
            [v.playlist.as_ref().map(|p| &p.windows), v.album.as_ref().map(|p| &p.windows), v.artist.as_ref().map(|p| &p.windows)]
                .into_iter()
                .flatten()
                .flat_map(|w| w.windows.values()),
        )
    }

    /// Une fenêtre grandit encore (`Application::has_frame_work`).
    pub(crate) fn lists_growing(&self) -> bool {
        self.list_windows().any(ListWindow::growing)
    }

    /// Un pas pour chaque fenêtre qui grandit (`Application::frame_work`) ; `true` si une
    /// vue change.
    pub(crate) fn lists_frame_work(&mut self) -> bool {
        let v = &mut self.views;
        let (folders, files) = v.folders.as_mut().map(|p| (&mut p.window, &mut p.files_window)).unzip();
        [
            v.albums.as_mut().map(|p| &mut p.window),
            v.artists.as_mut().map(|p| &mut p.window),
            v.genres.as_mut().map(|p| &mut p.window),
            v.genre.as_mut().map(|p| &mut p.window),
            folders,
            files,
            v.show.as_mut().map(|p| &mut p.window),
            v.tags.as_mut().map(|p| &mut p.window),
            Some(&mut v.queue_window),
            Some(&mut v.queue_past.window),
        ]
        .into_iter()
        .flatten()
        .chain(
            [v.playlist.as_mut().map(|p| &mut p.windows), v.album.as_mut().map(|p| &mut p.windows), v.artist.as_mut().map(|p| &mut p.windows)]
                .into_iter()
                .flatten()
                .flat_map(|w| w.windows.values_mut()),
        )
        .fold(false, |changed, w| w.advance(STEP) | changed)
    }
}
