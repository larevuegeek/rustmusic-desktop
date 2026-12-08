use super::list_window::{CEILING, CONTEXT, SLICE, STEP};
use crate::models::shared::{CarouselGeometry, ListWindow};

/// Fait grandir la fenêtre jusqu'au bout, comme les images successives.
fn settle(w: &mut ListWindow) {
    while w.advance(STEP) {}
}

/// Une zone dont on ne connaît que le décalage : sans vue mesurée, la capacité ne bouge pas.
fn at(offset: f32, max: f32) -> CarouselGeometry {
    CarouselGeometry {
        offset,
        max,
        ..Default::default()
    }
}

/// Une zone défilante modèle sur une liste de 1 841 éléments (les albums d'une bibliothèque).
/// Chaque élément fait `item` px (la hauteur d'une rangée de cartes divisée par les colonnes),
/// la vue `viewport` px, et l'ancrage du défilement garde l'élément regardé en place quand le
/// haut de la fenêtre bouge, comme `anchoring.rs` de karbon-ui.
struct Zone {
    window: ListWindow,
    columns: usize,
    item: f32,
    viewport: f32,
    offset: f32,
}

impl Zone {
    const LEN: usize = 1841;
    /// Cartes par rangée : 9 ne divise pas une tranche de 48, comme 10 en grande fenêtre.
    const COLUMNS: usize = 9;
    /// Hauteur d'une rangée de cartes.
    const ROW: f32 = 270.;

    /// La fenêtre ouverte sur l'élément `index`, au milieu de sa plage.
    fn at(index: usize, item: f32, viewport: f32) -> Self {
        Self::grid(Self::COLUMNS, index, item, viewport)
    }

    /// Une grille de `columns` cartes par rangée (1 : une liste).
    fn grid(columns: usize, index: usize, item: f32, viewport: f32) -> Self {
        let mut window = ListWindow::default();
        window.set_columns(columns);
        window.jump(index);
        let mut zone = Self {
            window,
            columns,
            item,
            viewport,
            offset: 0.,
        };
        zone.offset = zone.max() / 2.;
        zone
    }

    fn start(&self) -> usize {
        self.window.range(Self::LEN).start
    }

    fn extent(&self) -> f32 {
        self.window.range(Self::LEN).len() as f32 * self.item
    }

    fn max(&self) -> f32 {
        (self.extent() - self.viewport).max(0.)
    }

    /// Position, dans toute la liste, du haut de la vue.
    fn position(&self) -> f32 {
        self.start() as f32 * self.item + self.offset
    }

    /// Le haut de la fenêtre a quitté `before` : le décalage suit le contenu. Comme karbon-ui,
    /// la zone raccourcie ramène d'abord le décalage à son maximum, puis l'ancre replace la vue.
    fn anchor(&mut self, before: usize) {
        let moved = (self.start() as f32 - before as f32) * self.item;
        if moved > 0. {
            assert!(
                self.offset <= self.max() + 1.,
                "la tranche part alors que la vue ({}) dépasse la zone qui reste ({})",
                self.offset,
                self.max()
            );
        }
        self.offset = (self.offset - moved).clamp(0., self.max());
    }

    /// Un cran de molette de `delta` px (négatif : vers le haut), puis les images qui
    /// finissent d'agrandir la fenêtre.
    fn wheel(&mut self, delta: f32) {
        self.offset = (self.offset + delta).clamp(0., self.max());
        let before = self.start();
        let geometry = CarouselGeometry {
            offset: self.offset,
            max: self.max(),
            viewport: self.viewport,
            extent: self.extent(),
            width: 0.,
        };
        self.window.scrolled(geometry, Self::LEN, false);
        self.anchor(before);
        loop {
            let before = self.start();
            if !self.window.advance(STEP) {
                break;
            }
            self.anchor(before);
        }
        // Le haut de la fenêtre commence une rangée : sinon chaque carte change de colonne.
        assert_eq!(
            self.window.start % self.columns,
            0,
            "le haut est au milieu d'une rangée"
        );
    }
}

#[test]
fn a_new_window_shows_the_first_items() {
    let w = ListWindow::new(96);
    assert_eq!(w.range(1000), 0..96);
    assert_eq!(w.range(30), 0..30);
}

#[test]
fn approaching_the_bottom_grows_by_steps() {
    let mut w = ListWindow::new(96);
    assert!(w.scrolled(at(1000., 1200.), 1000, false));
    assert_eq!(w.range(1000), 0..96 + STEP);
    assert!(w.growing());
    settle(&mut w);
    assert!(!w.growing());
    // Le haut ne bouge pas avec la croissance : c'est `scrolled` qui lâche la tranche.
    assert_eq!(w.range(1000), 0..96 + SLICE);
}

/// Une fenêtre déjà assez grande pour lâcher sa tranche du haut (la vue de 1 000 px, ses deux
/// zones d'approche et la tranche), d'éléments de `item` px chacun.
fn grown(item: f32, offset: f32) -> (ListWindow, CarouselGeometry) {
    let mut w = ListWindow::new(96);
    while w.range(1000).len() < 240 {
        w.more(1000, true);
    }
    let extent = w.range(1000).len() as f32 * item;
    (
        w,
        CarouselGeometry {
            offset,
            max: extent - 1000.,
            viewport: 1000.,
            extent,
            width: 0.,
        },
    )
}

#[test]
fn the_top_slice_stays_while_the_view_is_in_its_first_rows() {
    // La vue est au bord de la tranche : une fois partie, la vue serait dans la zone
    // d'approche du haut et `previous` la rendrait aussitôt, une rangée en arrière.
    let item = 33.;
    let (mut w, geometry) = grown(item, SLICE as f32 * item + 40.);
    assert!(!w.scrolled(geometry, 1000, false));
    assert_eq!(w.range(1000).start, 0);
}

#[test]
fn the_top_slice_leaves_once_the_view_is_far_enough_below_it() {
    let item = 33.;
    let (mut w, geometry) = grown(item, (SLICE + 1) as f32 * item + 600.);
    assert!(w.scrolled(geometry, 1000, false));
    assert_eq!(w.range(1000).start, SLICE);
    // Et la vue n'est pas dans la zone d'approche du haut : rien ne la rend.
    let after = CarouselGeometry {
        offset: geometry.offset - SLICE as f32 * item,
        ..geometry
    };
    assert!(!w.scrolled(after, 1000, false));
}

#[test]
fn a_grid_slice_is_whole_rows() {
    let mut w = ListWindow::new(96);
    assert_eq!(w.slice(), SLICE);
    for columns in [1, 2, 7, 9, 10, 11, 17] {
        w.set_columns(columns);
        assert_eq!(w.slice() % columns, 0, "{columns}");
        assert!(
            w.slice() >= SLICE && w.slice() < SLICE + columns,
            "{columns}"
        );
    }
}

#[test]
fn a_jump_and_a_resize_start_on_a_row() {
    let mut w = ListWindow::new(96);
    w.set_columns(10);
    w.jump(503);
    assert_eq!(w.range(2000).start, 490);
    assert_eq!(w.target_slot(), Some(13));
    // Une fenêtre plus étroite : le haut recule au début de la rangée.
    assert!(!w.set_columns(7));
    assert_eq!(w.range(2000).start, 490);
    assert!(w.set_columns(9));
    assert_eq!(w.range(2000).start, 486);
    assert!(!w.set_columns(9));
}

#[test]
fn a_window_never_grows_past_the_list() {
    let mut w = ListWindow::new(96);
    assert!(!w.scrolled(at(1000., 1200.), 96, false));
    assert!(w.more(100, true));
    assert_eq!(w.range(100), 0..100);
    // Au-delà de la capacité, la première tranche part en haut (l'export n'a pas de vue).
    assert!(w.scrolled(at(0., 5000.), 100, true));
    assert_eq!(w.range(100), SLICE..100);
    assert!(!w.more(100, true));
}

#[test]
fn growing_does_not_stack_a_second_slice() {
    let mut w = ListWindow::new(96);
    assert!(w.more(1000, false));
    assert!(!w.more(1000, false));
}

#[test]
fn approaching_the_top_gives_back_the_slice_before() {
    let mut w = ListWindow::new(96);
    w.jump(500);
    assert_eq!(w.range(1000), 500 - CONTEXT..596 - CONTEXT);
    assert!(w.scrolled(at(100., 5000.), 1000, false));
    assert_eq!(w.range(1000).start, 500 - CONTEXT - SLICE);
    assert_eq!(w.range(1000).len(), 96);
}

#[test]
fn a_jump_targets_the_item_inside_a_new_zone() {
    let mut w = ListWindow::new(96);
    let view = w.view;
    w.jump(5);
    assert_eq!(w.range(1000), 0..96);
    assert_eq!(w.target_slot(), Some(5));
    assert_eq!(w.view, view + 1);
    w.reset();
    assert_eq!(w.target_slot(), None);
    assert_eq!(w.range(1000), 0..96);
}

/// Une grille de 9 colonnes (30 px par album) dans une grande fenêtre : la vue et les deux
/// zones d'approche (`NEAR`) ne tiennent pas dans les 96 éléments d'une fenêtre ordinaire, et
/// une tranche rendue en haut met le décalage dans la zone d'approche du bas.
const ITEM: f32 = 30.;
const VIEWPORT: f32 = 1400.;
/// Un cran de molette de souris à crans (une souris sans roue libre).
const NOTCH: f32 = 120.;

#[test]
fn scrolling_up_reaches_the_top_of_a_large_view() {
    let mut zone = Zone::at(900, ITEM, VIEWPORT);
    for notch in 0..2_000 {
        zone.wheel(-NOTCH);
        if zone.start() == 0 && zone.offset == 0. {
            return;
        }
        assert!(
            notch < 1_999,
            "bloqué à l'élément {}",
            zone.position() / ITEM
        );
    }
}

#[test]
fn scrolling_down_reaches_the_end_of_a_large_view() {
    let mut zone = Zone::at(900, ITEM, VIEWPORT);
    for _ in 0..2_000 {
        zone.wheel(NOTCH);
        if zone.start() + zone.window.range(Zone::LEN).len() == Zone::LEN
            && zone.offset == zone.max()
        {
            return;
        }
    }
    panic!("bloqué à l'élément {}", zone.position() / ITEM);
}

#[test]
fn no_notch_sends_the_view_backwards() {
    // Une tranche qui part sous la vue, puis qui revient aussitôt, la fait reculer d'une rangée.
    for direction in [-1., 1.] {
        let mut zone = Zone::at(900, ITEM, VIEWPORT);
        let mut last = zone.position();
        for notch in 0..400 {
            zone.wheel(direction * NOTCH);
            let now = zone.position();
            assert!(
                (now - last) * direction >= 0.,
                "cran {notch} : {last} -> {now}"
            );
            last = now;
        }
    }
}

#[test]
fn a_new_window_scrolled_down_from_the_top_never_goes_back() {
    let mut zone = Zone::at(0, ITEM, VIEWPORT);
    zone.offset = 0.;
    let mut last = zone.position();
    for notch in 0..400 {
        zone.wheel(NOTCH);
        let now = zone.position();
        assert!(now >= last, "cran {notch} : {last} -> {now}");
        last = now;
    }
}

#[test]
fn every_notch_moves_the_view_by_one_notch() {
    // Le retour au même point : la fenêtre bascule d'une tranche à l'autre et la vue n'avance
    // plus, dans un sens comme dans l'autre.
    for direction in [-1., 1.] {
        let mut zone = Zone::at(900, ITEM, VIEWPORT);
        let before = zone.position();
        for _ in 0..50 {
            zone.wheel(direction * NOTCH);
        }
        let moved = zone.position() - before;
        assert!(
            (moved - direction * 50. * NOTCH).abs() < 1.,
            "{direction} : {moved} px sur {}",
            50. * NOTCH
        );
    }
}

#[test]
fn the_window_fits_a_large_view_but_stays_bounded() {
    let mut w = ListWindow::default();
    let built = w.range(Zone::LEN).len();
    let geometry = CarouselGeometry {
        max: 5000.,
        viewport: VIEWPORT,
        extent: built as f32 * ITEM,
        ..Default::default()
    };
    w.scrolled(geometry, Zone::LEN, false);
    assert!(w.capacity >= SLICE + ((VIEWPORT + 2. * 600.) / ITEM).ceil() as usize);
    assert!(w.capacity <= CEILING);
    // Une vue démesurée ne dépasse pas le plafond.
    let huge = CarouselGeometry {
        viewport: 1e9,
        extent: built as f32,
        ..geometry
    };
    w.scrolled(huge, Zone::LEN, false);
    assert_eq!(w.capacity, CEILING);
}

#[test]
fn the_capacity_never_shrinks_and_ignores_an_unmeasured_view() {
    let mut w = ListWindow::default();
    let built = w.range(Zone::LEN).len() as f32;
    for geometry in [
        at(0., 5000.),
        CarouselGeometry {
            viewport: f32::NAN,
            extent: built * ITEM,
            ..at(0., 5000.)
        },
        CarouselGeometry {
            viewport: VIEWPORT,
            extent: 0.,
            ..at(0., 5000.)
        },
    ] {
        w.scrolled(geometry, Zone::LEN, false);
        assert_eq!(w.capacity, 96, "{geometry:?}");
    }
    // Une petite vue de grands éléments demande à peine plus : la tranche, ses deux zones
    // d'approche et la vue doivent tenir pour qu'elle puisse partir.
    let small = CarouselGeometry {
        viewport: 300.,
        extent: built * 200.,
        ..at(0., 5000.)
    };
    w.scrolled(small, Zone::LEN, false);
    let kept = w.capacity;
    assert!((96..=130).contains(&kept), "{kept}");
    // Et la capacité ne rétrécit jamais.
    let smaller = CarouselGeometry {
        viewport: 100.,
        extent: built * 200.,
        ..at(0., 5000.)
    };
    w.scrolled(smaller, Zone::LEN, false);
    assert_eq!(w.capacity, kept);
}

/// Onze cartes de 150 px séparées de 18 px dans une vue de 950 px.
fn eleven_cards(offset: f32) -> crate::models::shared::CarouselGeometry {
    let extent = 11. * 150. + 10. * 18.;
    crate::models::shared::CarouselGeometry {
        offset,
        max: extent - 950.,
        viewport: 950.,
        extent,
        width: 0.,
    }
}

#[test]
fn an_arrow_slides_by_whole_cards() {
    use super::carousel::slide_target;
    // 950 px tiennent 5 cartes entières (5 × 168 = 840).
    assert_eq!(slide_target(eleven_cards(0.), 0., true, 11), 840.);
    assert_eq!(slide_target(eleven_cards(840.), 840., false, 11), 0.);
}

#[test]
fn an_arrow_stops_at_the_ends() {
    use super::carousel::slide_target;
    let g = eleven_cards(840.);
    assert_eq!(slide_target(g, 840., true, 11), g.max);
    assert_eq!(slide_target(eleven_cards(100.), 100., false, 11), 0.);
}

#[test]
fn an_arrow_snaps_a_free_scroll_to_a_card() {
    use super::carousel::slide_target;
    // Vingt cartes, défilées à la main à 180 px : repart du bord de la 2e carte (168).
    let extent = 20. * 150. + 19. * 18.;
    let g = crate::models::shared::CarouselGeometry {
        offset: 180.,
        max: extent - 950.,
        viewport: 950.,
        extent,
        width: 0.,
    };
    assert_eq!(slide_target(g, 180., true, 20), 168. + 840.);
}

#[test]
fn a_glide_sets_the_arrows_once_and_never_rebuilds_on_the_way() {
    let mut s = crate::models::shared::CarouselScroll::default();
    assert!(s.scrolled(eleven_cards(0.)));
    assert!(!s.can_go_back() && s.can_go_forward());
    // La flèche : l'état d'arrivée tout de suite (la vue est rebâtie par le clic).
    s.glide(1, 840.);
    assert!(s.can_go_back());
    // Chaque image du glissement : rien à rebâtir, arrivée comprise.
    for offset in [12., 200., 600., 820., 840.] {
        assert!(!s.scrolled(eleven_cards(offset)), "{offset}");
    }
    assert!(!s.gliding);
}

#[test]
fn the_wheel_during_a_glide_hands_the_arrows_back_to_the_position() {
    let mut s = crate::models::shared::CarouselScroll::default();
    s.scrolled(eleven_cards(400.));
    s.glide(1, 0.);
    s.scrolled(eleven_cards(300.));
    // Molette vers la droite pendant le retour au début.
    s.scrolled(eleven_cards(350.));
    assert!(!s.gliding);
    assert!(s.can_go_back());
}

#[test]
fn a_grid_has_as_many_columns_as_the_width_allows() {
    use super::grid::{columns, genres, ALBUMS, ARTISTS};
    use crate::models::albums::ViewMode;
    // 2 262 px de zone, moins 88 de marges : 2 174 px, 10 cartes de 180 px et leurs 9 écarts de
    // 20 px (2 160 px) ; une onzième ferait 2 360 px.
    assert_eq!(columns(ViewMode::Grid, 2262., 2560., ALBUMS), 10);
    assert_eq!(columns(ViewMode::Grid, 2262., 2560., ARTISTS), 12);
    assert_eq!(columns(ViewMode::Grid, 2262., 2560., genres(2560.)), 9);
    // Pile à la limite : 6 cartes de 180 px et 5 écarts de 20 px font 1 180 px.
    assert_eq!(columns(ViewMode::Grid, 1180. + 88., 1500., ALBUMS), 6);
    assert_eq!(columns(ViewMode::Grid, 1180. + 88. - 1., 1500., ALBUMS), 5);
}

#[test]
fn grid_breakpoints_follow_the_window_width() {
    use super::grid::{columns, genres, ALBUMS};
    use crate::models::albums::ViewMode::Grid;
    assert_eq!(columns(Grid, 700., 900., genres(900.)), 3);
    assert_eq!(columns(Grid, 700., 901., genres(901.)), 2);
    assert_eq!(columns(Grid, 640., 767., ALBUMS), 3);
    assert_eq!(columns(Grid, 640., 768., ALBUMS), 2);
}

#[test]
fn a_list_or_an_unknown_width_has_one_column() {
    use super::grid::{columns, ALBUMS};
    use crate::models::albums::ViewMode;
    assert_eq!(columns(ViewMode::List, 2262., 2560., ALBUMS), 1);
    for width in [0., -5., f32::NAN, f32::INFINITY] {
        assert_eq!(columns(ViewMode::Grid, width, 2560., ALBUMS), 1, "{width}");
    }
    // Une zone très étroite garde une colonne.
    assert_eq!(columns(ViewMode::Grid, 100., 200., ALBUMS), 1);
}

/// Les largeurs de fenêtre d'un poste à l'autre : une liste, des grilles étroites, larges, et un
/// nombre premier qui ne divise rien.
const SETUPS: [usize; 9] = [1, 2, 3, 5, 7, 9, 10, 13, 17];

#[test]
fn every_setup_scrolls_both_ways_on_whole_rows_and_never_goes_back() {
    for columns in SETUPS {
        for direction in [-1., 1.] {
            let mut zone = Zone::grid(columns, 900, Zone::ROW / columns as f32, VIEWPORT);
            let mut last = zone.position();
            for notch in 0..500 {
                zone.wheel(direction * NOTCH);
                let now = zone.position();
                assert!(
                    (now - last) * direction >= 0.,
                    "{columns} colonnes, cran {notch} : {last} -> {now}"
                );
                last = now;
            }
        }
    }
}

#[test]
fn every_setup_reaches_both_ends_of_the_list() {
    for columns in SETUPS {
        let item = Zone::ROW / columns as f32;
        let mut down = Zone::grid(columns, 900, item, VIEWPORT);
        let reached = (0..3_000).any(|_| {
            down.wheel(NOTCH);
            down.start() + down.window.range(Zone::LEN).len() == Zone::LEN
                && down.offset == down.max()
        });
        assert!(
            reached,
            "{columns} colonnes : bloqué vers le bas à l'élément {}",
            down.position() / item
        );
        let mut up = Zone::grid(columns, 900, item, VIEWPORT);
        let reached = (0..3_000).any(|_| {
            up.wheel(-NOTCH);
            up.start() == 0 && up.offset == 0.
        });
        assert!(
            reached,
            "{columns} colonnes : bloqué vers le haut à l'élément {}",
            up.position() / item
        );
    }
}

#[test]
fn a_view_taller_than_the_ceiling_is_slower_but_never_stuck() {
    // 9 500 px de vue : la fenêtre ne peut plus tenir vue et zones d'approche, même au plafond.
    // La tranche ne part alors pas (elle ramènerait la vue dans la zone du haut) et la fenêtre
    // grandit jusqu'au bout de la liste au lieu de tourner en rond.
    let item = Zone::ROW / Zone::COLUMNS as f32;
    let mut zone = Zone::at(900, item, 9_500.);
    let reached = (0..3_000).any(|_| {
        zone.wheel(NOTCH);
        zone.offset == zone.max() && zone.start() + zone.window.range(Zone::LEN).len() == Zone::LEN
    });
    assert!(
        reached,
        "bloqué vers le bas à l'élément {}",
        zone.position() / item
    );
    let reached = (0..3_000).any(|_| {
        zone.wheel(-NOTCH);
        zone.start() == 0 && zone.offset == 0.
    });
    assert!(
        reached,
        "bloqué vers le haut à l'élément {}",
        zone.position() / item
    );
}

#[test]
fn a_false_column_count_cannot_empty_or_overflow_the_window() {
    use super::list_window::MAX_COLUMNS;
    let mut w = ListWindow::new(96);
    w.set_columns(usize::MAX);
    assert_eq!(w.columns, MAX_COLUMNS);
    assert!(w.slice() < 2 * SLICE + MAX_COLUMNS);
    w.set_columns(0);
    assert_eq!(w.columns, 1);
    // Une tranche plus grande que ce que la fenêtre garde ne la vide pas.
    w.set_columns(MAX_COLUMNS);
    w.more(5_000, true);
    let item = 30.;
    let extent = w.range(5_000).len() as f32 * item;
    for offset in [0., 1_000., 20_000., 1e9] {
        let geometry = CarouselGeometry {
            offset,
            max: extent,
            viewport: 1_000.,
            extent,
            width: 0.,
        };
        w.scrolled(geometry, 5_000, false);
        let range = w.range(5_000);
        assert!(range.start < range.end, "{offset} : {range:?}");
    }
    // Largeur absurde : le calcul de colonnes reste borné.
    use super::grid::{columns, ALBUMS};
    use crate::models::albums::ViewMode;
    assert_eq!(columns(ViewMode::Grid, 1e30, 1e30, ALBUMS), MAX_COLUMNS);
}

#[test]
fn the_row_count_does_not_change_what_a_list_does() {
    // Une liste (1 colonne) se comporte comme avant sur le reste : tranche de 48, sauts à
    // l'élément sans arrondi.
    let mut w = ListWindow::new(96);
    assert_eq!(w.slice(), SLICE);
    w.jump(503);
    assert_eq!(w.range(2000).start, 503 - CONTEXT);
    assert!(!w.set_columns(1));
}

#[test]
fn switching_between_grid_and_list_realigns_without_losing_the_item() {
    let mut w = ListWindow::new(96);
    w.set_columns(1);
    w.jump(503);
    let target = w.target;
    assert!(w.set_columns(10));
    let range = w.range(2000);
    assert_eq!(range.start % 10, 0);
    assert!(range.start <= 503 - CONTEXT && range.contains(&503));
    assert_eq!(w.target, target);
    assert!(!w.set_columns(1));
}
