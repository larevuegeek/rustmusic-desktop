use super::*;

#[test]
fn value_stays_inside_the_range() {
    assert_eq!(seek_range(30., 120.), (120., 30., 25.));
    // Position du morceau précédent, plus long : bornée à la durée.
    assert_eq!(seek_range(265., 182.4), (182.4, 182.4, 100.));
    assert_eq!(seek_range(-1., 100.).1, 0.);
}

#[test]
fn unknown_duration_or_nan_position_stay_valid() {
    assert_eq!(seek_range(265., 0.), (0.1, 0.1, 0.));
    assert_eq!(seek_range(f64::NAN, 100.), (100., 0., 0.));
    assert_eq!(seek_range(10., f64::NAN), (0.1, 0.1, 0.));
    assert_eq!(seek_range(f64::INFINITY, 100.).1, 0.);
}
