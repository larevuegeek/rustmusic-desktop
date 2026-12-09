use super::list_window::{AT_ONCE, CARDS, CONTEXT, STEP};
use crate::models::shared::ListWindow;

/// Laisse la fenêtre finir de grandir, image par image.
fn settle(w: &mut ListWindow) -> usize {
    let mut frames = 0;
    while w.advance(STEP) {
        frames += 1;
    }
    frames
}

#[test]
fn a_new_window_shows_the_first_items() {
    let w = ListWindow::default();
    assert_eq!(w.range(1000), 0..CARDS);
    assert_eq!(w.range(10), 0..10);
}

#[test]
fn a_large_request_below_grows_by_steps() {
    let mut w = ListWindow::default();
    let grow = AT_ONCE + 2 * STEP;
    assert!(w.requested(24..CARDS + grow, false));
    assert_eq!(w.range(1000).start, 24);
    assert_eq!(w.end, CARDS + STEP);
    assert!(w.growing());
    assert_eq!(settle(&mut w), grow / STEP - 1);
    assert_eq!(w.range(1000), 24..CARDS + grow);
    assert!(!w.growing());
}

#[test]
fn a_scroll_below_is_built_at_once() {
    let mut w = ListWindow::default();
    // Deux rangées de plus en bas, une de moins en haut : aucun trou dans la vue.
    assert!(w.requested(8..CARDS + 16, false));
    assert_eq!(w.range(1000), 8..CARDS + 16);
    assert!(!w.growing());
}

#[test]
fn the_same_request_twice_changes_nothing() {
    let mut w = ListWindow::default();
    assert!(w.requested(0..200, false));
    // Encore en train de grandir : la même demande ne relance rien.
    assert!(!w.requested(0..200, false));
    settle(&mut w);
    assert!(!w.requested(0..200, false));
}

#[test]
fn a_shrinking_request_applies_at_once() {
    let mut w = ListWindow::default();
    w.requested(0..400, true);
    assert!(w.requested(120..240, false));
    assert_eq!(w.range(1000), 120..240);
    assert!(!w.growing());
}

#[test]
fn a_far_request_is_built_at_once() {
    let mut w = ListWindow::default();
    // Barre de défilement tirée loin : rien en commun avec la plage bâtie.
    assert!(w.requested(5000..5120, false));
    assert_eq!(w.range(10_000), 5000..5120);
    assert!(!w.growing());
}

#[test]
fn an_export_builds_everything_at_once() {
    let mut w = ListWindow::default();
    assert!(w.requested(0..2000, true));
    assert_eq!(w.range(2000), 0..2000);
}

#[test]
fn a_shorter_list_shows_its_end() {
    let mut w = ListWindow::default();
    w.requested(900..1000, true);
    assert_eq!(w.range(300), 300 - CARDS..300);
}

#[test]
fn a_jump_targets_the_item_inside_a_new_zone() {
    let mut w = ListWindow::default();
    let view = w.view;
    w.jump(500);
    assert_eq!(w.view, view + 1);
    assert_eq!(w.range(1000), 500 - CONTEXT..500 - CONTEXT + CARDS);
    assert_eq!(w.target_slot(), Some(CONTEXT));
    w.reset();
    assert_eq!(w.range(1000), 0..CARDS);
    assert_eq!(w.target, None);
}

/// Onze cartes de 150 px séparées de 18 px dans une vue de 950 px.
fn eleven_cards(offset: f32) -> crate::models::shared::CarouselGeometry {
    let extent = 11. * 150. + 10. * 18.;
    crate::models::shared::CarouselGeometry { offset, max: extent - 950., viewport: 950., extent }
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
    let g = crate::models::shared::CarouselGeometry { offset: 180., max: extent - 950., viewport: 950., extent };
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
