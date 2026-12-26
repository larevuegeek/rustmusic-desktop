use super::*;

const LONG: f64 = 200.;

fn points(start: Option<f64>, end: Option<f64>) -> LoopPoints {
    LoopPoints { start, end }
}

#[test]
fn a_placed_after_b_removes_b() {
    let ab = points(Some(10.), Some(100.));
    assert_eq!(placed(ab, LoopEdge::A, 20., LONG), points(Some(20.), Some(100.)));
    assert_eq!(placed(ab, LoopEdge::A, 120., LONG), points(Some(120.), None));
    assert_eq!(placed(ab, LoopEdge::A, 99.5, LONG), points(Some(99.5), None), "moins d'une seconde de boucle");
}

#[test]
fn b_placed_before_a_removes_a() {
    let ab = points(Some(10.), Some(100.));
    assert_eq!(placed(ab, LoopEdge::B, 50., LONG), points(Some(10.), Some(50.)));
    assert_eq!(placed(ab, LoopEdge::B, 5., LONG), points(None, Some(5.)));
    assert_eq!(placed(ab, LoopEdge::B, 10.5, LONG), points(None, Some(10.5)));
}

#[test]
fn a_point_near_an_end_of_the_track_leaves_a_second() {
    assert_eq!(placed(points(None, None), LoopEdge::A, 199.8, LONG), points(Some(199.), None));
    assert_eq!(placed(points(None, None), LoopEdge::B, 0.2, LONG), points(None, Some(1.)));
}

#[test]
fn a_nudge_stops_at_one_second_and_at_the_ends() {
    let short = points(Some(10.), Some(11.005));
    assert_eq!(nudged(short, LoopEdge::A, LOOP_STEP, LONG), None);
    assert_eq!(nudged(short, LoopEdge::B, -LOOP_STEP, LONG), None);
    assert!(nudged(short, LoopEdge::A, -LOOP_STEP, LONG).is_some());
    assert_eq!(nudged(points(Some(0.), None), LoopEdge::A, -LOOP_STEP, LONG), None);
    assert_eq!(nudged(points(None, Some(LONG)), LoopEdge::B, LOOP_STEP, LONG), None);
    assert_eq!(nudged(points(None, Some(100.)), LoopEdge::A, LOOP_STEP, LONG), None, "point jamais posé");
}

#[test]
fn a_single_point_loops_to_an_end_of_the_track() {
    assert_eq!(bounds(points(Some(30.), None), LONG), Some((30., None)));
    assert_eq!(bounds(points(None, Some(90.)), LONG), Some((0., Some(90.))));
    assert_eq!(bounds(points(Some(30.), Some(LONG)), LONG), Some((30., None)), "B à la fin");
    assert_eq!(bounds(points(None, None), LONG), None);
    assert_eq!(bounds(points(Some(199.5), None), LONG), None);
    assert_eq!(bounds(points(Some(30.), None), 0.), None, "durée encore inconnue");
}

#[test]
fn hand_set_points_win_over_the_tags() {
    let (saved, tags) = (points(Some(5.), None), points(Some(10.), Some(100.)));
    assert_eq!(chosen(saved, tags, LONG), (saved, LoopSource::Library));
    assert_eq!(chosen(LoopPoints::default(), tags, LONG), (tags, LoopSource::Tags));
    let unset = (LoopPoints::default(), LoopSource::Unset);
    assert_eq!(chosen(LoopPoints::default(), LoopPoints::default(), LONG), unset);
    assert_eq!(chosen(LoopPoints::default(), tags, 60.), unset, "au-delà de la fin du titre");
    assert_eq!(chosen(LoopPoints::default(), points(Some(250.), None), LONG), unset);
}

#[test]
fn only_the_jump_from_b_to_a_counts_as_a_turn() {
    assert!(turned(99.8, 10.1, 10., 100.));
    assert!(!turned(50., 10.1, 10., 100.), "retour en arrière demandé");
    assert!(!turned(99.8, 60., 10., 100.));
    assert!(!turned(99.8, 100., 10., 100.));
    assert!(!turned(150., 10., 10., 200.));
}

#[test]
fn times_are_shown_to_the_millisecond() {
    assert_eq!(precise(74.312), "1:14.312");
    assert_eq!(precise(59.9996), "1:00.000");
    assert_eq!(precise(3723.004), "1:02:03.004");
}
