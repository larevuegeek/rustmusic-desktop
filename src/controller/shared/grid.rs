//! Le nombre de colonnes des grilles `repeat(auto-fill, minmax(min, 1fr))` des listes : la
//! fenêtre d'une liste (`ListWindow`) ne bouge que par rangées entières, sans quoi chaque carte
//! change de colonne quand une tranche part ou revient.

use super::list_window::MAX_COLUMNS;
use crate::models::albums::ViewMode;

/// Une grille d'un gabarit : largeur minimale d'une carte et écart entre cartes, en px.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Grid {
    min: f32,
    gap: f32,
}

/// `ui/templates/albums/AlbumList.ui` : `minmax(180px,1fr)`, `gap-x-5`.
pub(crate) const ALBUMS: Grid = Grid {
    min: 180.,
    gap: 20.,
};
/// `ui/templates/artists/ArtistList.ui` : `minmax(160px,1fr)`, `gap-x-5`.
pub(crate) const ARTISTS: Grid = Grid {
    min: 160.,
    gap: 20.,
};
/// `ui/templates/genres/GenreList.ui` : 220 px, ou 170 px avec `max-[900px]`.
pub(crate) fn genres(window_width: f32) -> Grid {
    Grid {
        min: if window_width <= 900. { 170. } else { 220. },
        gap: 18.,
    }
}

/// Marges latérales de la zone défilante de ces pages : `pl-4 md:pl-8 pr-10 md:pr-14`.
const INSET_WIDE: f32 = 32. + 56.;
const INSET_NARROW: f32 = 16. + 40.;
/// Karbon applique `md:` à la largeur logique de la fenêtre, quelle que soit la barre latérale.
const WIDE_FROM: f32 = 768.;

/// Cartes par rangée dans une zone de `width` px ; 1 pour une liste ou une largeur inconnue.
pub(crate) fn columns(mode: ViewMode, width: f32, window_width: f32, grid: Grid) -> usize {
    if mode != ViewMode::Grid || !width.is_finite() || width <= 0. {
        return 1;
    }
    let inset = if window_width >= WIDE_FROM {
        INSET_WIDE
    } else {
        INSET_NARROW
    };
    // `auto-fill` : autant de cartes de `min` que la largeur en tient, écarts compris.
    (((width - inset + grid.gap) / (grid.min + grid.gap)).floor() as usize).clamp(1, MAX_COLUMNS)
}
