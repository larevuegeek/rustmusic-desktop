//! La fenêtre glissante des listes en mémoire : elle grandit par pas à l'approche du bas,
//! recule d'une tranche vers le haut et saute à un élément (lettre).

use crate::app::music_app::MusicApp;
use crate::models::shared::{CarouselGeometry, ListWindow};
use std::ops::Range;

/// Éléments ajoutés quand on approche du bas, ou rendus quand on remonte.
pub(crate) const SLICE: usize = 48;

/// Éléments ajoutés par image quand la fenêtre grandit : une tranche entière d'un coup
/// dépasse le temps d'une image.
pub(crate) const STEP: usize = 12;

/// Éléments gardés au-dessus de l'élément visé (une rangée ou deux de grille).
pub(crate) const CONTEXT: usize = 12;

/// À moins de 600 px d'un bord de la zone, la tranche voisine se charge.
pub(crate) const NEAR: f32 = 600.;

/// Capacité des listes de cartes : au-delà, les passes sur tout l'arbre coûtent une image.
pub(crate) const CARDS: usize = 96;

/// Colonnes au plus : une largeur démesurée ou fausse ne rend pas une tranche plus grande
/// que la fenêtre.
pub(crate) const MAX_COLUMNS: usize = 64;

/// Limite de la capacité cible de `fit` : quatre fois la capacité des cartes. La fenêtre
/// peut la dépasser tant que retirer une tranche déplacerait la vue.
pub(crate) const CEILING: usize = 4 * CARDS;

impl Default for ListWindow {
    fn default() -> Self {
        Self::new(CARDS)
    }
}

impl ListWindow {
    pub(crate) fn new(capacity: usize) -> Self {
        Self {
            capacity,
            start: 0,
            end: capacity,
            target_end: 0,
            view: 0,
            target: None,
            columns: 1,
        }
    }

    /// Une nouvelle zone qui repart du haut (filtres, tri, autre liste).
    pub(crate) fn reset(&mut self) {
        self.start = 0;
        self.end = self.capacity;
        self.target_end = 0;
        self.target = None;
        self.view += 1;
    }

    /// Éléments d'une tranche : un nombre entier de rangées, pour que le haut de la fenêtre
    /// reste sur un début de rangée.
    pub(crate) fn slice(&self) -> usize {
        SLICE.next_multiple_of(self.columns)
    }

    /// Le nombre d'éléments par rangée de la zone. Un changement (fenêtre redimensionnée)
    /// ramène le haut de la fenêtre sur un début de rangée ; `true` si la vue change.
    pub(crate) fn set_columns(&mut self, columns: usize) -> bool {
        self.columns = columns.clamp(1, MAX_COLUMNS);
        let aligned = self.start / self.columns * self.columns;
        let moved = aligned != self.start;
        self.start = aligned;
        moved
    }

    /// La fenêtre est en train de grandir (`Application::has_frame_work`).
    pub(crate) fn growing(&self) -> bool {
        self.end < self.target_end
    }

    /// Agrandit la fenêtre d'au plus `step` éléments vers `target_end` ; `true` si la vue
    /// change. Le haut ne bouge pas ici : voir `trim`.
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

    /// Une tranche de plus en bas, par pas (`at_once` : toute la tranche, pour l'export).
    pub(crate) fn more(&mut self, len: usize, at_once: bool) -> bool {
        if self.end >= len || self.target_end > 0 {
            return false;
        }
        self.target_end = (self.end + self.slice()).min(len);
        self.advance(if at_once { self.slice() } else { STEP });
        true
    }

    /// Rend la tranche d'avant, en haut.
    pub(crate) fn previous(&mut self) -> bool {
        if self.start == 0 {
            return false;
        }
        self.start = self.start.saturating_sub(self.slice());
        self.end = self.end.min(self.start + self.capacity);
        self.target_end = 0;
        true
    }

    /// Une nouvelle zone qui commence un peu avant `index` et l'amène en haut.
    pub(crate) fn jump(&mut self, index: usize) {
        self.start = index.saturating_sub(CONTEXT) / self.columns * self.columns;
        self.end = self.start + self.capacity;
        self.target_end = 0;
        self.target = Some(index);
        self.view += 1;
    }

    /// Défilement de la zone : la tranche voisine à l'approche d'un bord, après avoir
    /// agrandi la fenêtre pour qu'elle tienne la vue (`fit`).
    pub(crate) fn scrolled(
        &mut self,
        geometry: CarouselGeometry,
        len: usize,
        at_once: bool,
    ) -> bool {
        self.fit(geometry, len);
        let CarouselGeometry { offset, max, .. } = geometry;
        if self.trim(geometry, len, at_once) {
            return true;
        }
        if max - offset < NEAR && self.end < len {
            return self.more(len, at_once);
        }
        if self.start > 0 && offset < NEAR {
            return self.previous();
        }
        false
    }

    /// Lâche la tranche du haut quand la fenêtre dépasse sa capacité, mais seulement quand la
    /// vue peut la laisser partir sans sortir de sa zone :
    ///
    /// - assez bas : une fois la tranche partie, la vue ne retombe pas dans la zone d'approche
    ///   du haut (`NEAR`), sinon `previous` la rendrait aussitôt et la vue reculerait d'une
    ///   rangée ;
    /// - assez haut : la zone défilante raccourcit de la tranche, et un décalage qui la dépasse
    ///   serait ramené au bord avant l'ancrage. L'ancrage replace bien la vue, mais le
    ///   défilement en cours (cran de molette animé) suit le déplacement mesuré après ce
    ///   rognage, plus petit que celui de la tranche, et finit une rangée et demie plus loin.
    ///
    /// Sans vue mesurée, rien ne part (hors export, sans vue).
    fn trim(&mut self, geometry: CarouselGeometry, len: usize, at_once: bool) -> bool {
        // Jamais plus que ce que la fenêtre garde : elle ne devient pas vide.
        if self.end - self.start <= self.capacity.max(self.slice()) || self.target_end > 0 {
            return false;
        }
        if !at_once {
            let built = self.range(len).len();
            if built == 0 || !(geometry.extent.is_finite() && geometry.extent > 0.) {
                return false;
            }
            let item = geometry.extent / built as f32;
            // Une rangée de marge : les rangées n'ont pas toutes la même hauteur.
            let leaving = (self.slice() + self.columns) as f32 * item;
            if geometry.offset < leaving + NEAR || geometry.max - geometry.offset < leaving {
                return false;
            }
        }
        self.start += self.slice();
        true
    }

    /// Agrandit la capacité pour qu'une tranche, la vue et les deux zones d'approche (`NEAR`)
    /// tiennent dans la fenêtre : `capacité ≥ SLICE + (vue + 2 × NEAR) / hauteur d'un élément`,
    /// et pour que la tranche puisse partir (`trim`) : deux tranches, la vue et une zone
    /// d'approche.
    ///
    /// Une tranche qui part en haut ramène le décalage de sa hauteur (l'ancrage du défilement
    /// garde l'élément regardé en place) ; une tranche rendue le relève d'autant. Sous cette
    /// capacité, la tranche déplacée fait passer d'une zone d'approche dans l'autre : après
    /// une tranche rendue en haut, le bas est proche et la tranche suivante la reprend,
    /// l'utilisateur tourne en rond au lieu de remonter. Au-dessus, le décalage retombe hors
    /// de la zone d'où il vient.
    ///
    /// La hauteur d'un élément est l'étendue mesurée divisée par les éléments bâtis ; un pas
    /// de marge couvre ce que l'étendue compte en plus (marges de la liste). La capacité ne
    /// fait que croître, jamais d'aller-retour, jusqu'à `CEILING`.
    fn fit(&mut self, geometry: CarouselGeometry, len: usize) {
        let built = self.range(len).len();
        let measured = |length: f32| length.is_finite() && length > 0.;
        if built == 0 || !measured(geometry.extent) || !measured(geometry.viewport) {
            return;
        }
        let item = geometry.extent / built as f32;
        // Un `as` de flottant vers entier sature : une vue démesurée donne `CEILING`.
        let in_view = ((geometry.viewport + 2. * NEAR) / item).ceil() as usize;
        let leaving = ((geometry.viewport + NEAR) / item).ceil() as usize;
        let needed = in_view
            .saturating_add(self.slice() + STEP)
            .max(leaving.saturating_add(2 * (self.slice() + self.columns) + STEP));
        self.capacity = self.capacity.max(needed.min(CEILING));
    }

    /// Les éléments à bâtir d'une liste de `len` éléments. Une liste devenue plus courte
    /// que le haut de la fenêtre montre sa fin.
    pub(crate) fn range(&self, len: usize) -> Range<usize> {
        if self.start >= len {
            return len.saturating_sub(self.capacity)..len;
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
            v.show.as_ref().map(|p| &p.window),
            v.tags.as_ref().map(|p| &p.window),
            Some(&v.queue_window),
        ]
        .into_iter()
        .flatten()
    }

    /// Une fenêtre grandit encore (`Application::has_frame_work`).
    pub(crate) fn lists_growing(&self) -> bool {
        self.list_windows().any(ListWindow::growing)
    }

    /// Un pas pour chaque fenêtre qui grandit (`Application::frame_work`) ; `true` si une
    /// vue change.
    pub(crate) fn lists_frame_work(&mut self) -> bool {
        let v = &mut self.views;
        [
            v.albums.as_mut().map(|p| &mut p.window),
            v.artists.as_mut().map(|p| &mut p.window),
            v.genres.as_mut().map(|p| &mut p.window),
            v.genre.as_mut().map(|p| &mut p.window),
            v.folders.as_mut().map(|p| &mut p.window),
            v.show.as_mut().map(|p| &mut p.window),
            v.tags.as_mut().map(|p| &mut p.window),
            Some(&mut v.queue_window),
        ]
        .into_iter()
        .flatten()
        .fold(false, |changed, w| w.advance(STEP) | changed)
    }
}
