use super::*;

fn turned(volume: u8, x: f32, y: f32) -> Option<u8> {
    WheelNotches::default().volume(volume, VolumeWheel::from_delta(x, y)?)
}

#[test]
fn a_notch_moves_the_volume_by_five_and_by_one_with_shift() {
    assert_eq!((turned(50, 0., -100.), turned(50, 0., 100.)), (Some(55), Some(45)));
    assert_eq!((turned(50, -100., 0.), turned(50, 100., 0.)), (Some(51), Some(49)));
    // Une seule ligne par cran, dans les réglages de Windows.
    assert_eq!(turned(50, 0., -33.), Some(55));
    assert_eq!((turned(98, 0., -100.), turned(100, 0., -100.), turned(3, 0., 100.)), (Some(100), None, Some(0)));
    assert_eq!(turned(50, 0., 0.), None);
}

#[test]
fn touchpad_steps_add_up_to_a_notch() {
    let mut notches = WheelNotches::default();
    let turns: i32 = (0..20).map(|_| notches.add(-4.)).sum();
    assert_eq!(turns, 2);
    // Un changement de sens repart de zéro.
    let mut notches = WheelNotches::default();
    assert_eq!((notches.add(-25.), notches.add(10.), notches.add(25.)), (0, 0, -1));
}

#[test]
fn a_locked_volume_ignores_the_wheel() {
    assert!(message(true, 0., -100.).is_none());
    assert!(matches!(message(false, 0., -100.), Some(Msg::VolumeWheel(_))));
}
